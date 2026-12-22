fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    let argument = args.next();
    if args.next().is_none() {
        match command.as_deref().and_then(std::ffi::OsStr::to_str) {
            Some("skill-samples") => {
                return mocon::skill_samples(argument.as_deref().map(std::path::Path::new));
            }
            Some(command) if argument.is_none() => return mocon::evaluate(command),
            _ => {}
        }
    }
    anyhow::bail!(
        "用法：mocon-eval <intent|document|quote|skill|memory|longmemeval|compare|release-check|batch> 或 mocon-eval skill-samples [样本清单.json]"
    )
}
