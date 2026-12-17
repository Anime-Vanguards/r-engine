-- The clocks as Roblox's reference states them (expected/docs_clocks.txt names the pages): tick "how much time has elapsed, in
-- seconds, since the Unix epoch" ("off by up to one second", and by whole hours across time zones), DateTime.now the current
-- moment, os.clock the seconds gone between two calls, and loadstring "disabled by default"
-- members: tick, DateTime.now, os.clock, loadstring
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
Show("tick-epoch", function()
	local Off = tick() - os.time()
	local Hours = math.round(Off / 900) * 900
	return `within 2 s of a time zone's clock {math.abs(Off - Hours) <= 2}, at most 14 h off {math.abs(Hours) <= 14 * 3600}`
end)
local function Grows(Read)
	local Start = Read()
	task.wait(0.5)
	local Gone = Read() - Start
	return Gone >= 0.45 and Gone < 2
end
Show("tick-elapsed", function()
	return Grows(tick)
end)
Show("os-clock-elapsed", function()
	return Grows(os.clock)
end)
Show("date-time-now", function()
	local Now = DateTime.now()
	return `near os.time {math.abs(Now.UnixTimestamp - os.time()) <= 1}, milliseconds agree {math.floor(Now.UnixTimestampMillis / 1000) == Now.UnixTimestamp}`
end)
Show("date-time-now-elapsed", function()
	return Grows(function()
		return DateTime.now().UnixTimestampMillis / 1000
	end)
end)
Show("loadstring-disabled", function()
	local Ok, Function = pcall(loadstring, "return 1")
	return not Ok or Function == nil
end)
