use crate::config::Config;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Grid,
    Quick,
    Search { query: String, limit: usize },
    Version,
    Help,
}

pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Command, String> {
    let Some(first) = args.next() else {
        return Ok(Command::Help);
    };
    match first.as_str() {
        "grid" => Ok(Command::Grid),
        "quick" => Ok(Command::Quick),
        "--version" => Ok(Command::Version),
        "--help" | "-h" => Ok(Command::Help),
        "--search" => {
            let query = args.next().ok_or("--search needs a query")?;
            let mut limit = Config::default().max_results;
            while let Some(flag) = args.next() {
                match flag.as_str() {
                    "--limit" => {
                        let value = args.next().ok_or("--limit needs a number")?;
                        limit = value.parse().map_err(|_| "--limit must be a number")?;
                    }
                    other => return Err(format!("unexpected argument: {other}")),
                }
            }
            Ok(Command::Search { query, limit })
        }
        other => Err(format!("unknown command: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modes() {
        assert!(matches!(
            parse(["grid".into()].into_iter()),
            Ok(Command::Grid)
        ));
        assert!(matches!(
            parse(["quick".into()].into_iter()),
            Ok(Command::Quick)
        ));
        assert!(matches!(
            parse(["--version".into()].into_iter()),
            Ok(Command::Version)
        ));
        assert!(parse(["--nope".into()].into_iter()).is_err());
    }

    #[test]
    fn parses_search_and_limit() {
        match parse(
            [
                "--search".into(),
                "laugh".into(),
                "--limit".into(),
                "3".into(),
            ]
            .into_iter(),
        )
        .unwrap()
        {
            Command::Search { query, limit } => {
                assert_eq!(query, "laugh");
                assert_eq!(limit, 3);
            }
            other => panic!("{other:?}"),
        }
    }
}
