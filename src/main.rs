use anyhow::Context;
use clap::Parser;
use log::{error, info, warn};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

#[cfg(target_os = "linux")]
use aya::programs::{Xdp, XdpFlags};

mod config;
mod core;
mod metrics;

use crate::config::LoadBalancerConfig;
use crate::core::lb::LoadBalancer;
use maslvs_common::{BackendKey, RealServer, VipKey, VipMeta};
use std::net::Ipv4Addr;

#[cfg(target_os = "linux")]
use aya::maps::HashMap;

fn parse_mac(s: &str) -> anyhow::Result<[u8; 6]> {
    let bytes: Vec<u8> = s
        .split(':')
        .map(|x| u8::from_str_radix(x, 16))
        .collect::<Result<Vec<_>, _>>()?;
    if bytes.len() != 6 {
        anyhow::bail!("Invalid MAC address: {}", s);
    }
    Ok(bytes.try_into().unwrap())
}

#[derive(Parser)]
#[command(name = "maslvs")]
#[command(about = "High performance L4 Load Balancer MVP in Rust")]
struct Cli {
    #[arg(short, long, value_name = "FILE")]
    config: PathBuf,

    #[arg(long, default_value = "xdp")]
    mode: String, // "xdp" or "user"

    #[arg(long, default_value = "eth0")]
    iface: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::init();
    let cli = Cli::parse();

    info!("Starting maslvs with config: {:?}", cli.config);

    if cli.mode == "xdp" {
        return run_xdp(&cli).await;
    }

    // Classic User Mode
    let config = match LoadBalancerConfig::load(cli.config.to_str().unwrap()) {
        Ok(c) => c,
        Err(e) => {
            error!("Failed to load config: {}", e);
            std::process::exit(1);
        }
    };

    let lb = LoadBalancer::new(config);
    let metrics = lb.metrics.clone();

    // Spawn stats thread
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(5));
        info!("--- Stats ---");
        info!("Packets Processed: {}", metrics.get_packets());
        info!("Active Sessions: {}", metrics.get_active_sessions());
    });

    // Run existing blocking LB in a blocking task to satisfy Tokio
    tokio::task::spawn_blocking(move || {
        lb.run();
    })
    .await?;

    Ok(())
}

#[cfg(target_os = "linux")]
async fn run_xdp(cli: &Cli) -> anyhow::Result<()> {
    // 1. 解除 RLIMIT_MEMLOCK 限制
    // eBPF map 和程序加载需要锁定内存，默认的系统限制通常不够，必须设为无限
    let rlim = libc::rlimit {
        rlim_cur: libc::RLIM_INFINITY,
        rlim_max: libc::RLIM_INFINITY,
    };
    let ret = unsafe { libc::setrlimit(libc::RLIMIT_MEMLOCK, &rlim) };
    if ret != 0 {
        warn!("remove limit on locked memory failed, ret is: {ret}");
    }

    // 2. 加载编译好的 eBPF 字节码
    // include_bytes_aligned! 宏会在编译时将 maslvs_ebpf 文件嵌入二进制
    // Aya 会自动解析 ELF 文件格式
    let mut ebpf = aya::Ebpf::load(aya::include_bytes_aligned!(concat!(
        env!("OUT_DIR"),
        "/maslvs_ebpf"
    )))?;

    // 3. 初始化 eBPF 日志系统
    // 使内核态的 info! 宏可以通过 perf event buffer 打印到用户态
    if let Err(e) = aya_log::EbpfLogger::init(&mut ebpf) {
        warn!("failed to initialize eBPF logger: {e}");
    }

    // --- POPULATE MAPS (Control Plane) ---
    // 加载配置文件
    let config = LoadBalancerConfig::load(cli.config.to_str().unwrap())?;

    info!("Populating BPF Maps based on config...");

    // Scope 1: Populate VIP_MAP
    {
        let mut vip_map: HashMap<_, VipKey, VipMeta> =
            HashMap::try_from(ebpf.map_mut("VIP_MAP").unwrap())?;

        for (svc_idx, svc) in config.services.iter().enumerate() {
            let vip_octets = match svc.address {
                std::net::IpAddr::V4(v4) => v4.octets(),
                _ => continue,
            };
            let vip_ip = u32::from_be_bytes(vip_octets);

            let proto = match svc.protocol.to_uppercase().as_str() {
                "TCP" => 6,
                "UDP" => 17,
                _ => {
                    warn!("Unknown protocol: {}", svc.protocol);
                    continue;
                }
            };

            let vip_key = VipKey {
                ip: vip_ip,
                port: svc.port,
                proto,
                _padding: [0; 5],
            };

            let vip_id = (svc_idx + 1) as u16;
            let meta = VipMeta {
                vip_id,
                backend_count: svc.real_servers.len() as u16,
            };
            vip_map.insert(vip_key, meta, 0)?;
            info!(
                "Added VIP: {}:{} ({}) -> ID {}",
                svc.address, svc.port, svc.protocol, vip_id
            );
        }
    } // vip_map dropped here, releasing borrow on ebpf

    // Scope 2: Populate BACKEND_MAP
    {
        let mut backend_map: HashMap<_, BackendKey, RealServer> =
            HashMap::try_from(ebpf.map_mut("BACKEND_MAP").unwrap())?;

        for (svc_idx, svc) in config.services.iter().enumerate() {
            let vip_id = (svc_idx + 1) as u16;

            for (i, backend) in svc.real_servers.iter().enumerate() {
                let b_octets = match backend.address {
                    std::net::IpAddr::V4(v4) => v4.octets(),
                    _ => continue,
                };
                let b_ip = u32::from_be_bytes(b_octets);
                let mac = parse_mac(&backend.mac)?;

                let b_key = BackendKey {
                    vip_id,
                    index: i as u16,
                };

                let rs = RealServer {
                    ip: b_ip,
                    port: backend.port,
                    mac,
                    _padding: [0; 2],
                };

                backend_map.insert(b_key, rs, 0)?;
                info!(
                    "  -> Backend [{}] {}:{} ({}) for VIP ID {}",
                    i, backend.address, backend.port, backend.mac, vip_id
                );
            }
        }
    } // backend_map dropped here
      // -------------------------------------

    // 4. 获取并加载 XDP 程序
    // "maslvs_xdp" 对应内核代码中被 #[xdp] 标记的函数名
    let program: &mut Xdp = ebpf.program_mut("maslvs_xdp").unwrap().try_into()?;
    program.load()?; // 这一步会将字节码注入内核并通过 Verifier 检查

    // 5. 挂载 (Attach) 程序到网卡
    // 这一步之后，eBPF 程序正式生效，开始拦截流经该网卡的流量
    // ATTACHMENT
    // Try SKB_MODE for max compatibility in virtual environments
    // Native XDP on veth can be flaky with checksum offloads/TX actions
    program
        .attach(&cli.iface, XdpFlags::SKB_MODE)
        .context("failed to attach the XDP program with SKB_MODE. Try sudo?")?;

    info!(
        "XDP Program attached to {} (SKB_MODE). Press Ctrl-C to exit.",
        cli.iface
    );

    // 6. 保持运行
    // 必须保持进程存活，否则程序退出时，eBPF 程序会被自动卸载 (除非 pin 到文件系统)
    tokio::signal::ctrl_c().await?;
    info!("Exiting...");

    Ok(())
}

#[cfg(not(target_os = "linux"))]
async fn run_xdp(_cli: &Cli) -> anyhow::Result<()> {
    anyhow::bail!("XDP mode is only supported on Linux")
}
