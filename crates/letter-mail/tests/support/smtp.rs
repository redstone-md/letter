use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Accepts one message and returns its raw text.
pub async fn receive_one_message(listener: tokio::net::TcpListener) -> std::io::Result<String> {
    let (stream, _) = listener.accept().await?;
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();
    writer.write_all(b"220 test\r\n").await?;
    let mut message = None;
    while let Some(line) = lines.next_line().await? {
        let reply: &[u8] = match line.split(' ').next().unwrap_or_default() {
            "EHLO" => b"250-test\r\n250 AUTH PLAIN LOGIN\r\n",
            "AUTH" => b"235 ok\r\n",
            "DATA" => {
                writer.write_all(b"354 go\r\n").await?;
                let mut text = String::new();
                while let Some(line) = lines.next_line().await?.filter(|line| line != ".") {
                    text.push_str(&line);
                    text.push('\n');
                }
                message = Some(text);
                b"250 ok\r\n"
            }
            "QUIT" => {
                writer.write_all(b"221 bye\r\n").await?;
                break;
            }
            _ => b"250 ok\r\n",
        };
        writer.write_all(reply).await?;
        if message.is_some() {
            break;
        }
    }
    Ok(message.unwrap_or_default())
}
