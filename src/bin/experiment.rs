use std::{fs::File, io::Write};
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let (data, csv) = api_schema_tester::lab::experiment().await?;
    let dir = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "target/experiment".into());
    std::fs::create_dir_all(&dir)?;
    serde_json::to_writer_pretty(File::create_new(dir.join("results.json"))?, &data)?;
    File::create_new(dir.join("trials.csv"))?.write_all(csv.as_bytes())?;
    println!(
        "Saved {} paired trials in {}",
        data["trials"].as_array().unwrap().len(),
        dir.display()
    );
    Ok(())
}
