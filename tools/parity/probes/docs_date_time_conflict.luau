-- What Roblox's reference states of a DateTime's ISO text read back as the same DateTime
-- (expected/docs_date_time_conflict.txt names the page), kept apart from docs_date_time.luau: an older measurement kept
-- by r-engine's tests disagrees, so r-engine stays as it is until Studio is recorded.
-- members: DateTime.fromIsoDate, DateTime:ToIsoDate
local function Line(Label, Function)
	local Ok, Text = pcall(Function)
	print(Label .. " " .. (if Ok then Text else "error " .. P.err(Text)))
end
-- "The value returned by this function could be passed to fromIsoDate() to produce the original DateTime"
Line("iso-round-trip", function()
	local Value = DateTime.fromUnixTimestampMillis(1615734566535)
	return tostring(DateTime.fromIsoDate(Value:ToIsoDate()) == Value)
end)
