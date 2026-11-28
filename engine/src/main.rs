use anyhow::Result;
use clap::{Parser, Subcommand};
use std::time::Duration;

use meridian::highlight::{Highlight, COLOR_RUNNING};
use meridian::ocr::{self, OcrOptions};
use meridian::session::Session;
use meridian::window::{self, WindowInfo};

#[derive(Parser)]
#[command(name = "meridian", version, about = "Meridian motoru: gercek tarayicilari ekrandan yonetir")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// TypeScript SDK icin protokol sunucusu (stdin/stdout)
    Serve,
    /// Acik pencereleri listele
    List {
        /// Tarayici olmayan pencereleri de goster
        #[arg(long)]
        all: bool,
    },
    /// Fareyle bir pencere sec (uzerine gel, tikla; Esc iptal)
    Pick {
        #[arg(long)]
        all: bool,
    },
    /// Pencereyi parlayan cerceveyle isaretle
    Highlight {
        /// Pencere kimligi ya da basliktan bir parca
        window: String,
        #[arg(long)]
        secs: Option<f32>,
    },
    /// Pencerenin ekran goruntusunu kaydet
    Shot {
        window: String,
        #[arg(short, long, default_value = "shot.png")]
        out: String,
    },
    /// Penceredeki yazilari oku
    Ocr {
        window: String,
        /// Kelime kelime koordinat yaz
        #[arg(long)]
        words: bool,
        #[arg(long)]
        lang: Option<String>,
    },
    /// Yazi ara (koordinatlar pencereye gore)
    Find { window: String, text: String },
    /// Imleci ekran noktasina tasi (tiklamaz) ve vardigi yeri yaz — fare kalibrasyonu icin
    Move {
        #[arg(allow_hyphen_values = true)]
        x: i32,
        #[arg(allow_hyphen_values = true)]
        y: i32,
    },
    /// Kurulu OCR dilleri
    Langs,
}

fn print_window(w: &WindowInfo) {
    println!(
        "{:<10} {:<12} {:>5}x{:<5}{}  {}",
        w.id,
        w.process,
        w.bounds.width(),
        w.bounds.height(),
        if w.minimized { " (kucuk)" } else { "" },
        w.title
    );
}

fn main() -> Result<()> {
    meridian::init();
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Serve => meridian::rpc::serve()?,
        Cmd::List { all } => {
            println!("{:<10} {:<12} {:<11}  BASLIK", "KIMLIK", "SUREC", "BOYUT");
            for w in if all { window::list_windows() } else { window::list_browsers() } {
                print_window(&w);
            }
        }
        Cmd::Pick { all } => {
            eprintln!("Bir pencerenin uzerine gelip tiklayin (Esc / sag tik = iptal)...");
            print_window(&meridian::picker::pick(!all, None)?);
        }
        Cmd::Highlight { window: sel, secs } => {
            let w = window::resolve(&sel, true)?;
            let _glow = Highlight::show(w.hwnd(), COLOR_RUNNING);
            print_window(&w);
            std::thread::sleep(Duration::from_secs_f32(secs.unwrap_or(f32::MAX / 4.0).min(86_400.0)));
        }
        Cmd::Shot { window: sel, out } => {
            let s = Session::new(window::resolve(&sel, true)?.id)?;
            let f = s.capture()?;
            f.save_png(&out)?;
            println!("{}x{} -> {out}", f.width, f.height);
        }
        Cmd::Ocr { window: sel, words, lang } => {
            let s = Session::new(window::resolve(&sel, true)?.id)?;
            let t = std::time::Instant::now();
            let (_, r) = s.read(&OcrOptions { lang, ..Default::default() })?;
            eprintln!("# {} kelime, {} satir, {:?}", r.words.len(), r.lines.len(), t.elapsed());
            if words {
                for w in &r.words {
                    let (cx, cy) = w.center();
                    println!("{:>5},{:<5} {}", cx.round(), cy.round(), w.text);
                }
            } else {
                r.lines.iter().for_each(|l| println!("{l}"));
            }
        }
        Cmd::Find { window: sel, text } => {
            let s = Session::new(window::resolve(&sel, true)?.id)?;
            let found = s.find(&text, &OcrOptions::default())?;
            if found.is_empty() {
                eprintln!("bulunamadi");
                std::process::exit(1);
            }
            for m in found {
                let (cx, cy) = m.center();
                println!("({}, {}) skor={:.1}  \"{}\"", cx.round(), cy.round(), m.score, m.text);
            }
        }
        Cmd::Move { x, y } => {
            meridian::input::move_to(x, y)?;
            let (cx, cy) = meridian::input::cursor();
            println!("hedef ({x},{y}) -> imlec ({cx},{cy}){}", if (cx, cy) == (x, y) { "  tam" } else { "  SAPMA" });
        }
        Cmd::Langs => ocr::available_languages()?.iter().for_each(|l| println!("{l}")),
    }
    Ok(())
}
