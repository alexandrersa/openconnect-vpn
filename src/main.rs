use std::{process::ExitCode, sync::Arc};

use eframe::{NativeOptions, egui};
use openconnect_vpn_gui::{
    infrastructure::OpenConnectBackend,
    ui::{VpnApp, configure_fonts, configure_visuals},
};

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("--version") | Some("-V") => {
            println!("openconnect-vpn-gui {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some("--doctor") => return run_doctor(),
        Some("--help") | Some("-h") => {
            print_help();
            return ExitCode::SUCCESS;
        }
        _ => {}
    }

    match run_gui() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("failed to start the interface: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_gui() -> eframe::Result<()> {
    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([560.0, 760.0])
            .with_min_inner_size([440.0, 600.0])
            .with_resizable(true)
            .with_icon(app_icon())
            .with_title("OpenConnect VPN"),
        ..Default::default()
    };

    eframe::run_native(
        "OpenConnect VPN",
        options,
        Box::new(|cc| {
            configure_fonts(&cc.egui_ctx, false);
            configure_visuals(&cc.egui_ctx);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(VpnApp::new(Arc::new(
                OpenConnectBackend::default(),
            ))))
        }),
    )
}

fn run_doctor() -> ExitCode {
    let report = OpenConnectBackend::default().doctor();
    println!("{}", report.render());

    if report.is_ready() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_help() {
    println!(
        "openconnect-vpn-gui {}\n\n\
         Usage:\n  \
         openconnect-vpn-gui            open the graphical interface\n  \
         openconnect-vpn-gui --doctor   report platform capabilities and dependencies\n  \
         openconnect-vpn-gui --version  print the version\n  \
         openconnect-vpn-gui --help     show this help",
        env!("CARGO_PKG_VERSION")
    );
}

/// Draws a small shield-with-check icon at runtime, so the app keeps a real
/// window icon without shipping a binary asset.
fn app_icon() -> egui::IconData {
    const SIZE: u32 = 64;
    let mut rgba = vec![0_u8; (SIZE * SIZE * 4) as usize];
    let green = [14_u8, 122, 68];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = x as f32 + 0.5 - SIZE as f32 / 2.0;
            let py = y as f32 + 0.5 - SIZE as f32 / 2.0;
            let radius = (px * px + py * py).sqrt();
            let index = ((y * SIZE + x) * 4) as usize;

            if radius > 30.0 {
                continue;
            }

            let first_stroke = distance_to_segment(px, py, -12.0, 2.0, -3.0, 11.0);
            let second_stroke = distance_to_segment(px, py, -3.0, 11.0, 13.0, -10.0);
            let color = if first_stroke.min(second_stroke) <= 3.5 {
                [255_u8, 255, 255]
            } else {
                green
            };

            rgba[index] = color[0];
            rgba[index + 1] = color[1];
            rgba[index + 2] = color[2];
            rgba[index + 3] = 255;
        }
    }

    egui::IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    }
}

fn distance_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let abx = bx - ax;
    let aby = by - ay;
    let apx = px - ax;
    let apy = py - ay;
    let length_squared = abx * abx + aby * aby;
    let t = if length_squared == 0.0 {
        0.0
    } else {
        ((apx * abx + apy * aby) / length_squared).clamp(0.0, 1.0)
    };
    let closest_x = ax + t * abx;
    let closest_y = ay + t * aby;

    ((px - closest_x).powi(2) + (py - closest_y).powi(2)).sqrt()
}
