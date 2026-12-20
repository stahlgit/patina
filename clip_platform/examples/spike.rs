use arboard::Clipboard;

fn main() -> Result<(), arboard::Error> {
    let mut clipboard = Clipboard::new()?;
    println!("Clipboard now: {:?}", clipboard.get_text());
    clipboard.set_text("hello from Rust")?;
    // Wayland serves content only while this process is alive
    std::thread::sleep(std::time::Duration::from_secs(30));
    Ok(())
}
