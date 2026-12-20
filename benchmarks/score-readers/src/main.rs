//! Isolated measurements on the fixed, trusted corpus. No application entry point.
use std::{
    env,
    error::Error,
    fs,
    io::{Cursor, Read, Write},
};
#[cfg(not(feature = "zip9"))]
use zip8 as zip;
#[cfg(feature = "zip9")]
use zip9 as zip;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn extract(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut manifest = String::new();
    archive
        .by_name("META-INF/container.xml")?
        .read_to_string(&mut manifest)?;
    let doc = roxmltree::Document::parse(&manifest)?;
    let path = doc
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or("no rootfile")?;
    let mut xml = Vec::new();
    archive.by_name(path)?.read_to_end(&mut xml)?;
    Ok(xml)
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let op = args.next().ok_or("missing reader")?;
    let data = fs::read(args.next().ok_or("missing path")?)?;
    match op.as_str() {
        "abc" => println!(
            "{}",
            abc_parser::abc::tune_book(std::str::from_utf8(&data)?)?
                .tunes
                .len()
        ),
        "rewrite" => {
            use abc_parser::datatypes::writer::ToABC;
            print!(
                "{}",
                abc_parser::abc::tune_book(std::str::from_utf8(&data)?)?.to_abc()
            );
        }
        "collision" => {
            let text = std::str::from_utf8(&data)?;
            let other = text.replace("C1/3", "C100000000/300000001");
            assert_ne!(other, text);
            println!(
                "{}",
                abc_parser::abc::tune_book(text)? == abc_parser::abc::tune_book(&other)?
            );
        }
        "voice" => {
            let voice = args.next().ok_or("missing voice")?;
            for n in
                concert_voice::score::read_vocal_part(std::str::from_utf8(&data)?, &voice)?.notes
            {
                println!(
                    "{}\t{}\t{}\t{}\t{}",
                    n.bar,
                    n.beat,
                    n.duration,
                    n.midi.map_or(String::new(), |v| v.to_string()),
                    n.tied_forward
                );
            }
        }
        "musicxml" => {
            let score = musicxml::read_score_data_partwise(data)?;
            std::io::stdout()
                .write_all(&musicxml::write_partwise_score_data(&score, false, false)?)?;
        }
        "tree" | "tree-dtd" | "stream" => {
            let xml = if data.starts_with(b"PK") {
                extract(&data)?
            } else {
                data
            };
            let text = std::str::from_utf8(&xml)?;
            if op == "stream" {
                use quick_xml::events::Event;
                let mut reader = quick_xml::Reader::from_str(text);
                let mut output = std::io::BufWriter::new(std::io::stdout());
                loop {
                    let start = reader.buffer_position();
                    match reader.read_event()? {
                        Event::Start(tag) | Event::Empty(tag) => {
                            writeln!(
                                output,
                                "{}\t{}\t{}",
                                tag.local_name().as_ref(),
                                start,
                                reader.buffer_position()
                            )?;
                        }
                        Event::Eof => return Ok(()),
                        _ => {}
                    }
                }
            }
            let options = roxmltree::ParsingOptions {
                allow_dtd: op == "tree-dtd",
                ..Default::default()
            };
            let doc = roxmltree::Document::parse_with_options(text, options)?;
            let root = doc.root_element();
            if !root.has_tag_name("score-partwise") {
                return Err("expected score-partwise".into());
            }
            for node in doc.descendants().filter(|n| n.is_element()) {
                println!(
                    "{}\t{}\t{}",
                    node.tag_name().name(),
                    node.range().start,
                    node.range().end
                );
            }
        }
        _ => return Err("unknown reader".into()),
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
mod offline {
    use quick_xml::events::Event;
    use std::cell::RefCell;

    thread_local! {
        static DATA: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn reserve(size: usize) -> *mut u8 {
        DATA.with_borrow_mut(|data| {
            data.resize(size, 0);
            data.as_mut_ptr()
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn notes() -> usize {
        DATA.with_borrow(|data| {
            let Ok(xml) = super::extract(data) else {
                return 0;
            };
            let Ok(text) = std::str::from_utf8(&xml) else {
                return 0;
            };
            let mut reader = quick_xml::Reader::from_str(text);
            let mut count = 0;
            loop {
                match reader.read_event() {
                    Ok(Event::Start(tag) | Event::Empty(tag))
                        if tag.local_name().as_ref() == "note" =>
                    {
                        count += 1
                    }
                    Ok(Event::Eof) => return count,
                    Err(_) => return 0,
                    _ => {}
                }
            }
        })
    }
}
