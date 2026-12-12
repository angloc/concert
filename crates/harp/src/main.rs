use concert_harp::Request;

#[path = "../../stereo/native.rs"]
mod native;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    native::run()
}
