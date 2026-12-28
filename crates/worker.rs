//! Private, length-prefixed stdin/stdout protocol. Only model weights live
//! between calls. No audio or text crosses the desktop control socket.
use anyhow::{Result, ensure};
use std::io::{self, BufRead, Write};

pub fn serve(infer: impl FnMut(&[u8]) -> Result<String>) -> Result<()> {
    process(io::stdin().lock(), io::stdout().lock(), infer)
}

fn process(
    mut input: impl BufRead,
    mut output: impl Write,
    mut infer: impl FnMut(&[u8]) -> Result<String>,
) -> Result<()> {
    output.write_all(b"KJ01")?;
    output.flush()?;
    while !input.fill_buf()?.is_empty() {
        let mut size = [0; 4];
        input.read_exact(&mut size)?;
        let len = u32::from_le_bytes(size) as usize;
        // Two minutes of mono PCM16 at the maximum capture rate is ~23 MB.
        ensure!(len <= 32 * 1024 * 1024, "request too large");
        let mut request = vec![0; len];
        input.read_exact(&mut request)?;
        let text = infer(&request)?;
        let reply = text.trim().as_bytes();
        output.write_all(&u32::try_from(reply.len())?.to_le_bytes())?;
        output.write_all(reply)?;
        output.flush()?;
    }
    Ok(())
}

#[test]
fn requests_are_framed_and_truncation_fails() {
    let mut out = vec![];
    process(&b"\x03\0\0\0a\nb\x02\0\0\0hi"[..], &mut out, |bytes| {
        Ok(String::from_utf8(bytes.to_vec())?)
    })
    .unwrap();
    assert_eq!(out, b"KJ01\x03\0\0\0a\nb\x02\0\0\0hi");
    for data in [&b"\x01"[..], b"\x02\0\0\0a", b"\xff\xff\xff\xff"] {
        assert!(process(data, io::sink(), |_| panic!("unexpected inference")).is_err());
    }
}
