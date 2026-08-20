use serde_json::Value;

fn main() {
    // Read one JSON request from stdin, write one JSON response to stdout.
    let mut input = String::new();
    std::io::stdin().read_line(&mut input).expect("read stdin");
    let _req: Value = serde_json::from_str(input.trim()).expect("parse JSON request");
    // Full implementation is provided by a later task.
    let response = serde_json::json!({"error": "not implemented"});
    println!("{}", response);
}
