// The command a capture runs its probes in Roblox Studio through (R_ENGINE_PARITY_CAPTURE; README.md "Capture harness contract"),
// for tools/parity/run.mjs --capture and tools/text-faces.mjs. A capture may only come from an unmodified Studio, run and signed in
// normally, through its documented scripting and plugin APIs (CONTRIBUTING.md "Measuring against Studio"), so a command that names
// a simulator is refused.
const SIMULATOR = /roblox[-_]?sim|capture[-_]sim|simjob|simslots/i;

/** The command, or an Error saying why there is none to run. */
export function captureCommand(env = process.env) {
	const command = env.R_ENGINE_PARITY_CAPTURE;
	if (!command) throw new Error("a capture runs through the command R_ENGINE_PARITY_CAPTURE names; tools/parity/README.md says what it is given and must write");
	if (SIMULATOR.test(command)) throw new Error("R_ENGINE_PARITY_CAPTURE names a simulator: a capture comes from an unmodified Roblox Studio (CONTRIBUTING.md, \"Measuring against Studio\")");
	return command;
}
