fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    taikyoku_shogi::training::rolling_policy::command(&args)
}
