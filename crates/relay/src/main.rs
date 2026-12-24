//! The helping computer on its own, for when the Manager is not there.
//! `op-relay 'chess://event/{id}?lan={address}' [folder]`

use std::{
    net::{Ipv4Addr, TcpListener},
    path::PathBuf,
    process::ExitCode,
    thread,
};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some((id, from)) = args.next().as_deref().and_then(op_relay::parse) else {
        eprintln!("usage: op-relay 'chess://event/{{id}}?lan={{address}}' [folder for the copy]");
        return ExitCode::FAILURE;
    };
    let dir = args.next().map_or_else(|| PathBuf::from("relay"), PathBuf::from);
    let follow = match op_relay::Follow::start(&id, from, &dir) {
        Ok(Some(follow)) => follow,
        Ok(None) => {
            eprintln!("{from} does not answer, and there is no copy from before in {}.", dir.display());
            return ExitCode::FAILURE;
        }
        Err(error) => {
            eprintln!("Cannot keep a copy in {}: {error}", dir.display());
            return ExitCode::FAILURE;
        }
    };
    // The usual port first, so that the code survives a restart.
    let any = |port| TcpListener::bind((Ipv4Addr::UNSPECIFIED, port));
    let listener = match any(8737).or_else(|_| any(0)) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("Cannot listen: {error}");
            return ExitCode::FAILURE;
        }
    };
    let Ok(port) = listener.local_addr().map(|a| a.port()) else { return ExitCode::FAILURE };
    let here = op_relay::local_address().map_or_else(|_| "THIS-COMPUTERS-ADDRESS".to_owned(), |ip| ip.to_string());
    println!("Passing the event on. For phones and other helping computers:");
    println!("chess://event/{id}?lan={here}:{port}");
    println!("Stop with Ctrl-C.");
    let file = follow.file();
    thread::spawn(move || {
        let mut was = !follow.live();
        loop {
            if follow.live() != was {
                was = follow.live();
                println!("{}", if was { "Following the other computer." } else { "The other computer does not answer. Handing out the last copy." });
            }
            thread::sleep(std::time::Duration::from_secs(1));
        }
    });
    op_relay::serve(listener, id, file);
    ExitCode::SUCCESS
}
