use std::{
    io::{self, BufRead},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, sleep},
    time::Duration,
};

use clap::Parser;
use evdev::{Device, EventType, InputEvent, KeyCode};
use shared::{
    Config,
    config::Printer,
    eyre_prelude::*,
    identity::{create_identity, read_signing_key, signature_to_base64},
    log_prelude::*,
    tracing::*,
};

use crate::star_driver::TSP100II;

mod escpos;
mod star_driver;

#[derive(Parser)]
#[command(name = "printer")]
struct Cli {
    #[arg(short, long)]
    amount: Option<usize>,

    #[arg(short, long, default_value = "false")]
    no_print: bool,

    /// Print when the foot pedal input device emits a key press instead of reading newlines from
    /// stdin. Find the device with `evtest` or `ls /dev/input/by-id/`. Without root, grant access
    /// with a udev rule using `TAG+="uaccess"` or by adding your user to the `input` group.
    #[arg(long, env = "C3PLACE_PEDAL_DEVICE", value_name = "DEVICE")]
    pedal: Option<PathBuf>,

    /// Key code that triggers a print when using --pedal.
    #[arg(long, default_value = "KEY_ENTER")]
    pedal_key: KeyCode,
}

fn is_pedal_press(event: &InputEvent, key: KeyCode) -> bool {
    event.event_type() == EventType::KEY && KeyCode::new(event.code()) == key && event.value() == 1
}

fn forward_pedal_events(device: &mut Device, key: KeyCode, sender: &Sender<()>) -> io::Result<()> {
    loop {
        for event in device.fetch_events()? {
            if !is_pedal_press(&event, key) {
                continue;
            }
            if sender.send(()).is_err() {
                return Ok(());
            }
        }
    }
}

fn spawn_pedal_reader(path: &Path, key: KeyCode) -> Result<Receiver<()>> {
    let mut device = Device::open(path)
        .wrap_err_with(|| format!("Failed to open input device {}", path.display()))?;
    device
        .grab()
        .wrap_err_with(|| format!("Failed to grab input device {}", path.display()))?;
    info!(
        "Grabbed pedal input device {} ({})",
        path.display(),
        device.name().unwrap_or("unknown")
    );

    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        if let Err(err) = forward_pedal_events(&mut device, key, &sender) {
            error!("Failed to read pedal events: {err}");
        }
        if let Err(err) = device.ungrab() {
            warn!("Failed to ungrab pedal input device: {err}");
        }
    });
    Ok(receiver)
}

fn spawn_stdin_reader() -> Receiver<()> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            if let Err(err) = line {
                error!("Failed to read line from stdin: {err}");
                break;
            }
            if sender.send(()).is_err() {
                break;
            }
        }
    });
    receiver
}

fn wait_for_trigger(receiver: &Receiver<()>, trigger_source: &str) -> bool {
    info!("Waiting for next {trigger_source}");
    receiver.recv().is_ok()
}

fn print_bon(config: &shared::config::PrinterConfig, url: &str) -> Result<()> {
    match config.printer {
        Printer::TSP100II => {
            let printer = TSP100II::new(config.clone());
            printer.print_bon(url)?;
        }
        Printer::TMT20III => {
            escpos::print_bon(config, url)?;
        }
    }
    Ok(())
}

pub fn main() -> Result<()> {
    install_tracing("RUST_LOG")?;
    let Cli {
        amount,
        no_print,
        pedal,
        pedal_key,
    } = Cli::parse();

    let config = Config::new(None)?;

    let Some(signing_key_path) = config.signing_key else {
        bail!("Got no path for the signing key");
    };
    let signer = read_signing_key(&signing_key_path)?;

    let triggered_by_pedal = pedal.is_some();
    let receiver = match pedal {
        Some(path) => spawn_pedal_reader(&path, pedal_key)?,
        None => spawn_stdin_reader(),
    };

    let should_wait = amount.is_none() || triggered_by_pedal;
    let trigger_source = if triggered_by_pedal {
        "pedal press"
    } else {
        "newline"
    };

    let mut counter = 0;
    while amount.is_none_or(|amount| counter < amount) {
        if should_wait && !wait_for_trigger(&receiver, trigger_source) {
            info!("Input has been closed, shutting down");
            return Ok(());
        }

        info!("Printing QR Code Nr. {counter}");

        let (id, signature) = create_identity(&signer)?;
        let base_64_sig = signature_to_base64(&signature);

        let url = format!(
            "{}/register?id={id}&signature={base_64_sig}",
            config.server.base_url.trim_end_matches('/')
        );

        info!("Creating new identity QR code with URL: {url}");

        if !no_print {
            print_bon(&config.printer, &url).wrap_err("Failed printing")?;
        } else {
            println!("{url}");
        }

        sleep(Duration::from_secs(config.printer.timeout));

        receiver.try_iter().count();

        counter += 1;
    }

    Ok(())
}
