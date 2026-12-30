// Cargo starts this in place of each integration test binary in the jobs that use the runner. It passes the command line on and exits
// with the runner's code. It is a file of its own so that the runner never has to check whether it was started as a
// script: a runner that skipped its work would exit 0 without running the test binary, and every test binary would pass.
import { main } from "../release/common.mjs";
import { run } from "./test-runner.mjs";

await main(() => { process.exitCode = run(process.argv.slice(2)); });
