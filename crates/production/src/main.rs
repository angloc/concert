use concert_production::Request;
use std::fs::{self, File};
use std::io::BufWriter;

#[path = "../../stereo/native.rs"]
mod native;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let [flag, input, output] = args.as_slice()
        && flag == "--wav"
    {
        let request = Request::decode(&fs::read(input)?)?;
        return request.write_wav(BufWriter::new(File::create(output)?));
    }
    native::run()
}
