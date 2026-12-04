//! Offline utility calculator; deliberately separate from the native solve worker.
use riverline_solver::utility_model::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    schema: String,
    request_id: String,
    command: Command,
}

#[derive(Deserialize)]
#[serde(
    tag = "operation",
    content = "input",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
enum Command {
    Icm(IcmInput),
    CashTerminal(ChipTerminalInput),
    TournamentTerminal(TournamentTerminalInput),
    HuIcmActions(HuIcmActionInput),
}

fn evaluate(request: Request) -> Result<Value, String> {
    if request.schema != "riverline-utility/1"
        || request.request_id.is_empty()
        || request.request_id.len() > 128
        || !request
            .request_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("unsupported utility schema or invalid requestId".into());
    }
    let values = match request.command {
        Command::Icm(input) => serde_json::to_value(exact_icm(&input)?),
        Command::CashTerminal(input) => serde_json::to_value(cash_terminal_values(&input)?),
        Command::TournamentTerminal(input) => {
            serde_json::to_value(tournament_terminal_values(&input)?)
        }
        Command::HuIcmActions(input) => serde_json::to_value(hu_icm_action_values(&input)?),
    }
    .map_err(|e| e.to_string())?;
    Ok(
        json!({"schema": "riverline-utility/1", "requestId": request.request_id,
              "ok": true, "values": values, "strategySolved": false}),
    )
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    loop {
        let mut line = Vec::new();
        let count = reader.by_ref().take(65_537).read_until(b'\n', &mut line)?;
        if count == 0 {
            break;
        }
        if count > 65_536 {
            writeln!(
                stdout,
                "{}",
                json!({"schema":"riverline-utility/1", "ok":false, "error":"request exceeds 64KiB"})
            )?;
            break;
        }
        let result = serde_json::from_slice::<Request>(&line)
            .map_err(|e| e.to_string())
            .and_then(evaluate);
        let response = result.unwrap_or_else(
            |message| json!({"schema":"riverline-utility/1", "ok":false, "error":message}),
        );
        writeln!(stdout, "{response}")?;
        stdout.flush()?;
    }
    Ok(())
}
