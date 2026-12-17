-- DateTime as Roblox's reference states it (expected/docs_date_time.txt names the page): the constructors' 0 and 1970
-- defaults, seconds and milliseconds since the epoch, the documented 1400-9999 limits, the time value table's keys and
-- round trips, fromUniversalTime's invalid dates (errors), rollover of out-of-range time units and rounding down,
-- fromIsoDate's example and nil on failure, ToIsoDate's format, equality by UnixTimestampMillis, and every composite and
-- elemental format token's en-us (and composite zh-cn) form from the page's tables, read on September 4, 1986 at 20:30:25
-- members: DateTime.fromUnixTimestamp, DateTime.fromUnixTimestampMillis, DateTime.fromUniversalTime
-- members: DateTime.fromLocalTime, DateTime.fromIsoDate, DateTime.UnixTimestamp, DateTime.UnixTimestampMillis
-- members: DateTime:ToUniversalTime, DateTime:ToLocalTime, DateTime:ToIsoDate, DateTime:FormatUniversalTime, DateTime:FormatLocalTime
-- not counted (only type, existence, no-error or a read-back): DateTime.now
local function Line(Label, Function)
	local Ok, Text = pcall(Function)
	print(Label .. " " .. (if Ok then Text else "error " .. P.err(Text)))
end
local Keys = { "Year", "Month", "Day", "Hour", "Minute", "Second", "Millisecond" }
local function Parts(Table)
	local Out = {}
	for _, Key in Keys do
		table.insert(Out, P.num(Table[Key]))
	end
	return table.concat(Out, " ")
end
local function Utc(Value)
	return Parts(Value:ToUniversalTime())
end
local function Stamps(Value)
	return P.nums(Value.UnixTimestamp, Value.UnixTimestampMillis)
end
local function Throws(Function, ...)
	return tostring(not pcall(Function, ...))
end

Line("now-typeof", function()
	return typeof(DateTime.now())
end)
-- unixTimestamp and unixTimestampMillis default to 0
Line("from-unix-default", function()
	return Stamps(DateTime.fromUnixTimestamp())
end)
Line("from-unix-millis-default", function()
	return Stamps(DateTime.fromUnixTimestampMillis())
end)
Line("from-unix", function()
	return Stamps(DateTime.fromUnixTimestamp(526249825))
end)
Line("from-unix-utc", function()
	return Utc(DateTime.fromUnixTimestamp(526249825))
end)
Line("from-unix-millis", function()
	return Stamps(DateTime.fromUnixTimestampMillis(1615734566535)) .. " " .. Utc(DateTime.fromUnixTimestampMillis(1615734566535))
end)
Line("epoch-utc", function()
	return Utc(DateTime.fromUnixTimestamp(0))
end)
Line("before-epoch-utc", function()
	return Utc(DateTime.fromUnixTimestamp(-86400))
end)
-- "Must be between -17,987,443,200 and 253,402,300,799 (approximately years 1400 to 9999)"
Line("lowest-utc", function()
	return Utc(DateTime.fromUnixTimestamp(-17987443200))
end)
Line("highest-utc", function()
	return Utc(DateTime.fromUnixTimestamp(253402300799))
end)
Line("lowest-millis-utc", function()
	return Utc(DateTime.fromUnixTimestampMillis(-17987443200000))
end)
Line("highest-millis-utc", function()
	return Utc(DateTime.fromUnixTimestampMillis(253402300799999))
end)
-- the table holds Year, Month, Day, Hour, Minute, Second and Millisecond
Line("utc-keys", function()
	local Names = {}
	for Key in DateTime.fromUnixTimestamp(526249825):ToUniversalTime() do
		table.insert(Names, Key)
	end
	table.sort(Names)
	return table.concat(Names, ",")
end)
Line("local-keys", function()
	local Names = {}
	for Key in DateTime.fromUnixTimestamp(526249825):ToLocalTime() do
		table.insert(Names, Key)
	end
	table.sort(Names)
	return table.concat(Names, ",")
end)
-- "The values within this table could be passed to fromUniversalTime() (fromLocalTime()) to produce the original DateTime"
Line("utc-round-trip", function()
	local Value = DateTime.fromUnixTimestampMillis(1615734566535)
	local T = Value:ToUniversalTime()
	return tostring(DateTime.fromUniversalTime(T.Year, T.Month, T.Day, T.Hour, T.Minute, T.Second, T.Millisecond) == Value)
end)
Line("local-round-trip", function()
	local Value = DateTime.fromUnixTimestampMillis(1615734566535)
	local T = Value:ToLocalTime()
	return tostring(DateTime.fromLocalTime(T.Year, T.Month, T.Day, T.Hour, T.Minute, T.Second, T.Millisecond) == Value)
end)
-- "Omitted values are assumed to be their lowest value in their normal range, except for year which defaults to 1970"
Line("from-utc-default", function()
	return Stamps(DateTime.fromUniversalTime())
end)
Line("from-utc-year", function()
	return Stamps(DateTime.fromUniversalTime(2020))
end)
Line("from-utc", function()
	return Stamps(DateTime.fromUniversalTime(1986, 9, 4, 20, 30, 25))
end)
Line("from-utc-millis", function()
	return Stamps(DateTime.fromUniversalTime(1986, 9, 4, 20, 30, 25, 123))
end)
Line("from-utc-leap-day", function()
	return Stamps(DateTime.fromUniversalTime(2020, 2, 29))
end)
-- "Date units ... that produce an invalid date will raise an error. For example, January 32nd or February 29th on a non-leap year"
Line("from-utc-january-32-throws", function()
	return Throws(DateTime.fromUniversalTime, 2020, 1, 32)
end)
Line("from-utc-february-29-throws", function()
	return Throws(DateTime.fromUniversalTime, 2021, 2, 29)
end)
Line("from-utc-month-13-throws", function()
	return Throws(DateTime.fromUniversalTime, 2021, 13, 1)
end)
Line("from-local-february-29-throws", function()
	return Throws(DateTime.fromLocalTime, 2021, 2, 29)
end)
-- "90 minutes will cause the hour to roll over by 1; -10 seconds will cause the minute value to roll back by 1"
Line("from-utc-90-minutes", function()
	return Utc(DateTime.fromUniversalTime(2020, 1, 1, 0, 90))
end)
Line("from-utc-minus-10-seconds", function()
	return Utc(DateTime.fromUniversalTime(2020, 1, 1, 0, 1, -10))
end)
Line("from-utc-1500-ms", function()
	return Utc(DateTime.fromUniversalTime(2020, 1, 1, 0, 0, 0, 1500))
end)
-- "providing 2.5 hours will be equivalent to providing 2 hours, not 2 hours 30 minutes"
Line("from-utc-2.5-hours", function()
	return Utc(DateTime.fromUniversalTime(2020, 1, 1, 2.5))
end)
-- a local time read back as local time
Line("from-local-to-local", function()
	return Parts(DateTime.fromLocalTime(1986, 9, 4, 20, 30, 25, 123):ToLocalTime())
end)
Line("from-local-default-to-local", function()
	return Parts(DateTime.fromLocalTime():ToLocalTime())
end)
Line("from-local-format-local", function()
	return DateTime.fromLocalTime(1986, 9, 4, 20, 30, 25):FormatLocalTime("LLLL", "en-us")
end)
Line("from-local-format-local-lts", function()
	return DateTime.fromLocalTime(1986, 9, 4, 20, 30, 25):FormatLocalTime("LTS", "en-us")
end)
-- "2020-01-02T10:30:45Z, which represents January 2nd 2020 at 10:30 AM, 45 seconds"; nil when parsing fails
Line("from-iso", function()
	return Stamps(DateTime.fromIsoDate("2020-01-02T10:30:45Z")) .. " " .. Utc(DateTime.fromIsoDate("2020-01-02T10:30:45Z"))
end)
Line("from-iso-fails", function()
	return tostring(DateTime.fromIsoDate("not a date"))
end)
Line("to-iso", function()
	return DateTime.fromUniversalTime(2020, 1, 2, 10, 30, 45):ToIsoDate()
end)
-- "The value returned by this function could be passed to fromIsoDate() to produce the original DateTime"
Line("iso-round-trip", function()
	local Value = DateTime.fromUnixTimestampMillis(1615734566535)
	return tostring(DateTime.fromIsoDate(Value:ToIsoDate()) == Value)
end)
-- "DateTime objects are equal if and only if their UnixTimestampMillis properties are equal"
Line("equal-seconds-millis", function()
	return tostring(DateTime.fromUnixTimestamp(5) == DateTime.fromUnixTimestampMillis(5000))
end)
Line("equal-off-by-one-ms", function()
	return tostring(DateTime.fromUnixTimestamp(5) == DateTime.fromUnixTimestampMillis(5001))
end)

-- the String Format tables, read on 1986-09-04 20:30:25.123 UTC (a Thursday, day 247 of the year)
local Evening = DateTime.fromUnixTimestampMillis(526249825123)
for _, Token in { "LT", "LTS", "L", "l", "LL", "ll", "LLL", "lll", "LLLL", "llll" } do
	Line("en-us-" .. Token, function()
		return Evening:FormatUniversalTime(Token, "en-us")
	end)
end
for _, Token in { "LT", "LTS", "L", "l", "LL", "ll", "LLL", "lll", "LLLL", "llll" } do
	Line("zh-cn-" .. Token, function()
		return Evening:FormatUniversalTime(Token, "zh-cn")
	end)
end
local Elemental = { "YY", "YYYY", "M", "MM", "MMM", "MMMM", "D", "DD", "DDD", "DDDD", "d", "dd", "ddd", "dddd", "H", "HH", "h", "hh", "m", "mm", "s", "ss", "S", "SS", "SSS", "A", "a" }
for _, Token in Elemental do
	Line("token-" .. Token, function()
		return Evening:FormatUniversalTime(Token, "en-us")
	end)
end
-- 1987-01-05 08:05:03.007 UTC: a Monday, day 5, morning, single-digit fields
local Morning = DateTime.fromUniversalTime(1987, 1, 5, 8, 5, 3, 7)
for _, Token in Elemental do
	Line("morning-" .. Token, function()
		return Morning:FormatUniversalTime(Token, "en-us")
	end)
end
-- 1986-09-07 00:00:00 UTC, a Sunday at midnight: d is 0 and h is 12
local Midnight = DateTime.fromUniversalTime(1986, 9, 7)
for _, Token in { "d", "dd", "ddd", "dddd", "H", "h", "hh", "A", "LT" } do
	Line("midnight-" .. Token, function()
		return Midnight:FormatUniversalTime(Token, "en-us")
	end)
end
-- the format parameter's example
Line("format-ymd", function()
	return Evening:FormatUniversalTime("YYYY-MM-DD", "en-us")
end)
