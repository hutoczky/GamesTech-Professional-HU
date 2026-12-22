mod fs_tx;
mod vdf;
mod dune;
mod build_guard;
mod honeycomb;
mod sub2;
mod updater;
mod seven_days;
mod peripeteia;
mod main_sequence;
mod nomad;
mod starfield;
mod file_tx;
mod myst4;
mod myst5;
mod tlc;
mod scrap;
mod scrap_text;
mod scrap_watch;
mod planet;
mod dispatch;
mod elite;
mod update_auth;
mod update_handoff;
use anyhow::{bail, Context, Result};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
pub static CANCELLED: AtomicBool = AtomicBool::new(false);
fn arg_value(args: &[String], name: &str) -> Result<String> {
    let v: Vec<&String> = args.windows(2).filter_map(|x| (x[0] == name).then_some(&x[1])).collect();
    if v.len()!=1 { bail!("Hiányzó vagy többszörös argumentum: {name}"); }
    Ok(v[0].to_owned())
}
fn run() -> Result<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") => { println!("GamesTech HU Rust {}",option_env!("GAMESTECH_UPDATE_CURRENT_VERSION").unwrap_or("R16.10.3 (internal)")); Ok(0) },
        Some(id @ ("dune"|"honeycomb"|"subnautica2"|"7dtd"|"peripeteia"|"mainseq"|"nomad"|"myst4"|"myst5"|"tlc"|"scrap"|"planet")) => {
            let action=args.get(1).context("Hiányzó Dune művelet")?;
            if args.len()!=6 { bail!("Használat: dune ACTION --game PATH --component PATH"); }
            let game=PathBuf::from(arg_value(&args,"--game")?);let component=PathBuf::from(arg_value(&args,"--component")?);
            match id {"dune"=>dune::run(action,game,component)?,"honeycomb"=>honeycomb::run(action,game,component)?,"subnautica2"=>sub2::run(action,game,component)?,"7dtd"=>seven_days::run(action,game,component)?,"peripeteia"=>peripeteia::run(action,game,component)?,"mainseq"=>main_sequence::run(action,game,component)?,"nomad"=>nomad::run(action,game,component)?,"myst4"=>myst4::run(action,game,component)?,"myst5"=>myst5::run(action,game,component)?,"tlc"=>tlc::run(action,game,component)?,"scrap"=>scrap::run(action,game,component)?,"planet"=>planet::run(action,game,component)?,_=>unreachable!()};
            Ok(0)
        },
        Some("planet-detect") => {
            if args.len()!=1{bail!("Használat: planet-detect")};
            println!("{}",fs_tx::path_string(&planet::detect()?)?);Ok(0)
        },
        Some("planet-resolve") => {
            if args.len()!=3{bail!("Használat: planet-resolve --path PATH")};
            println!("{}",fs_tx::path_string(&planet::locate(PathBuf::from(arg_value(&args,"--path")?))?)?);Ok(0)
        },
        Some("build-guard") => {
            let action=args.get(1).context("Hiányzó build guard művelet")?;
            if args.len()!=8 { bail!("Használat: build-guard ACTION --id ID --game PATH --mode MODE"); }
            build_guard::run(action,&arg_value(&args,"--id")?,PathBuf::from(arg_value(&args,"--game")?),&arg_value(&args,"--mode")?)
        },
        Some("starfield") => {
            let action=args.get(1).context("Hiányzó Starfield művelet")?;
            if args.len()!=6&&args.len()!=8{bail!("Használat: starfield ACTION --game PATH --component PATH [--my-games PATH]")}
            let my=if args.len()==8{Some(PathBuf::from(arg_value(&args,"--my-games")?))}else{None};
            starfield::run(action,PathBuf::from(arg_value(&args,"--game")?),PathBuf::from(arg_value(&args,"--component")?),my)?;
            Ok(0)
        },
        Some("update") => {
            if args.len()!=7 {bail!("Használat: update --root PATH --platform linux|windows --parent-pid PID");}
            updater::prepare(PathBuf::from(arg_value(&args,"--root")?),&arg_value(&args,"--platform")?,arg_value(&args,"--parent-pid")?.parse()?)?;
            Ok(0)
        },
        Some("update-helper") => {
            if args.len()!=3{bail!("Hiányzó frissítő átadási terv")}
            update_handoff::helper(PathBuf::from(arg_value(&args,"--plan")?))?;Ok(0)
        },
        Some("update-recover") => {
            if args.len()!=3{bail!("Hiányzó helyreállítási terv")}
            update_handoff::recover(PathBuf::from(arg_value(&args,"--plan")?))?;Ok(0)
        },
        Some("update-config") => {
            if args.len()!=1{bail!("Használat: update-config")}
            let (key,seq,version)=updater::trust()?;
            let origin=update_auth::base(option_env!("GAMESTECH_UPDATE_AUTH_ORIGIN").context("Hiányzó hitelesítési origin")?)?;
            let hex=key.iter().map(|b|format!("{b:02x}")).collect::<String>();
            println!("{}", serde_json::json!({"public_key_hex":hex,"sequence":seq,"version":version,"auth_origin":origin.origin().ascii_serialization()}));Ok(0)
        },
        Some("release-verify") => {
            if args.len()!=5{bail!("Használat: release-verify --zip PATH --manifest PATH")}
            let (key,seq,version)=updater::trust()?;
            let envelope=std::fs::read(arg_value(&args,"--manifest")?)?;
            let verified=updater::verify_envelope(&envelope,&key,chrono::Utc::now().timestamp())?;
            if !verified.manifest.auth_required||verified.manifest.version!=version||verified.manifest.sequence!=seq{bail!("Eltérő aláírt kiadásazonosító")}
            let temp=tempfile::tempdir()?;
            let path=updater::extract_verified(&PathBuf::from(arg_value(&args,"--zip")?),&temp.path().join("unpack"),&verified)?;
            updater::verify_tree(&path,&verified)?;
            println!("[OK] Aláírás, csomag SHA-256, teljes fa és kiadásazonosító ellenőrizve. Nem történt telepítés.");
            Ok(0)
        },
        Some("hub-audit") => {
            if args.len()!=3{bail!("Használat: hub-audit --root PATH")}
            dispatch::audit(PathBuf::from(arg_value(&args,"--root")?))
        },
        Some("hub-action") => {
            if args.len()!=9{bail!("Használat: hub-action --root PATH --id ID --game PATH --action ACTION")}
            dispatch::run(PathBuf::from(arg_value(&args,"--root")?),&arg_value(&args,"--id")?,&arg_value(&args,"--action")?,PathBuf::from(arg_value(&args,"--game")?))
        },
        Some(other) => bail!("A(z) {other} modul még nincs natívra átültetve; belső jelölt, nem telepítési kiadás."),
        None => bail!("Belső jelölt: dune / honeycomb / subnautica2 / build-guard / --version"),
    }
}
fn main() {
    if let Err(e)=ctrlc::set_handler(|| CANCELLED.store(true,Ordering::SeqCst)) {
        eprintln!("[HIBA] A biztonságos megszakítás nem állítható be: {e}");
        std::process::exit(2);
    }
    let code=match run() { Ok(code)=>code,Err(e)=>{eprintln!("[HIBA] {e:#}");if CANCELLED.load(Ordering::SeqCst){130}else{1}} };
    std::process::exit(code);
}
