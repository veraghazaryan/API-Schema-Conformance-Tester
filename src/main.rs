use api_schema_tester::{
    ontology::parse,
    runner::{Options, run},
};
use clap::Parser;
use std::{fs, process::ExitCode};

#[tokio::main]
async fn main() -> ExitCode {
    match execute().await {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::from(2)
        }
    }
}
async fn execute() -> anyhow::Result<u8> {
    let options = Options::parse();
    if let (Some(spec), Some(output)) = (&options.spec, &options.json)
        && output.exists()
    {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let (a, b) = (spec.metadata()?, output.metadata()?);
            anyhow::ensure!(
                (a.dev(), a.ino()) != (b.dev(), b.ino()),
                "report would overwrite input contract"
            );
        }
        anyhow::ensure!(
            spec.canonicalize()? != output.canonicalize()?,
            "report would overwrite input contract"
        );
    }
    let input = match &options.spec {
        Some(path) => {
            use std::io::Read;
            let mut data = String::new();
            fs::File::open(path)?
                .take(1_048_577)
                .read_to_string(&mut data)?;
            anyhow::ensure!(data.len() <= 1_048_576, "spec exceeds 1 MiB");
            data
        }
        None => include_str!("../demo.yaml").to_owned(),
    };
    let contract = parse(&input)?;
    if let Some(path) = options.export_model {
        let model = contract.select(options.strategy, options.extended, options.pairs);
        serde_json::to_writer_pretty(fs::File::create_new(path)?, &model)?;
        return Ok(0);
    }
    let report = run(contract, &options).await?;
    print!("{}", report.summary());
    if let Some(path) = options.json {
        fs::write(path, serde_json::to_vec_pretty(&report)?)?;
    }
    if report.errors > 0 {
        return Ok(2);
    }
    Ok(u8::from(options.fail_on_fault && report.faults > 0))
}
