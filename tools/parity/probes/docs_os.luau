-- os as Roblox's reference states it (expected/docs_os.txt names the page), nothing that depends on the clock or time zone:
-- os.clock a number that does not go back; os.date's "!*t" table at the Unix epoch and at the page's example moment
-- (12 February 2024, 14:14:35 PST), the fields' documented ranges for the current time, the specifiers whose text is the
-- same in every time zone at that moment, each specifier agreeing with the "*t" table's field, "%%"; os.difftime as
-- t2 - t1; os.time an integer, a table read as UTC, and os.date's table taken back
-- members: os.date, os.difftime, os.time
local function Integer(Value)
	return type(Value) == "number" and math.floor(Value) == Value
end
-- the page's example: February 12th, 2024 at 2:14:35 PM Pacific Standard Time (UTC-8), so 22:14:35 UTC
local Example = 1707776075

-- clock: seconds as a number, from a baseline that system clock changes do not move
local Clock1 = os.clock()
local Clock2 = os.clock()
print("clock-type " .. type(Clock1))
print("clock-not-backwards " .. tostring(Clock2 >= Clock1))

-- "!*t": the UTC fields; wday counts from Sunday, yday from 1 January
local Epoch = os.date("!*t", 0)
print("date-utc-epoch " .. P.nums(Epoch.year, Epoch.month, Epoch.day, Epoch.hour, Epoch.min, Epoch.sec, Epoch.wday, Epoch.yday) .. " " .. tostring(Epoch.isdst))
local Utc = os.date("!*t", Example)
print("date-utc-example " .. P.nums(Utc.year, Utc.month, Utc.day, Utc.hour, Utc.min, Utc.sec, Utc.wday, Utc.yday) .. " " .. tostring(Utc.isdst))
print("date-utc-leap-day " .. P.nums(os.date("!*t", 951782400).month, os.date("!*t", 951782400).day, os.date("!*t", 951782400).yday))
-- the current time's fields, within the ranges the page gives
local Now = os.date("!*t")
print("date-now-types " .. tostring(Integer(Now.year) and Integer(Now.month) and Integer(Now.wday) and Integer(Now.yday) and Integer(Now.day) and Integer(Now.hour) and Integer(Now.min) and Integer(Now.sec)) .. " isdst " .. type(Now.isdst))
print("date-now-ranges " .. tostring(Now.month >= 1 and Now.month <= 12 and Now.wday >= 1 and Now.wday <= 7 and Now.yday >= 1 and Now.yday <= 366 and Now.day >= 1 and Now.day <= 31 and Now.hour >= 0 and Now.hour <= 23 and Now.min >= 0 and Now.min <= 59 and Now.sec >= 0 and Now.sec <= 60))
local LocalNow = os.date("*t")
print("date-local-now-ranges " .. tostring(LocalNow.month >= 1 and LocalNow.month <= 12 and LocalNow.wday >= 1 and LocalNow.wday <= 7 and LocalNow.hour >= 0 and LocalNow.hour <= 23 and type(LocalNow.isdst) == "boolean"))
-- in every time zone (UTC-12 to UTC+14) the example moment falls on 12 or 13 February 2024
local Local = os.date("*t", Example)
print("date-local-example " .. P.nums(Local.year, Local.month) .. " " .. tostring(Local.day == 12 or Local.day == 13))
print("date-format-type " .. type(os.date("%Y", Example)))
print("date-format-year-month " .. os.date("%Y-%m %y", Example))
print("date-format-percent " .. os.date("%%", Example))
-- each specifier agrees with the "*t" field it names ("%w": the weekday from 0, Sunday, as "1" is Monday; "%I": the
-- 12-hour clock; "%p": "AM" or "PM"), at the example moment and at the epoch
for _, Moment in { Example, 0, 951782400 } do
	local Fields = os.date("*t", Moment)
	local Twelve = if Fields.hour % 12 == 0 then 12 else Fields.hour % 12
	local Checks = {
		["%Y"] = Fields.year,
		["%m"] = Fields.month,
		["%d"] = Fields.day,
		["%H"] = Fields.hour,
		["%M"] = Fields.min,
		["%S"] = Fields.sec,
		["%j"] = Fields.yday,
		["%w"] = Fields.wday - 1,
		["%y"] = Fields.year % 100,
		["%I"] = Twelve,
	}
	local Wrong = {}
	for _, Specifier in { "%Y", "%m", "%d", "%H", "%M", "%S", "%j", "%w", "%y", "%I" } do
		if tonumber(os.date(Specifier, Moment)) ~= Checks[Specifier] then
			table.insert(Wrong, Specifier)
		end
	end
	if os.date("%p", Moment) ~= (if Fields.hour < 12 then "AM" else "PM") then
		table.insert(Wrong, "%p")
	end
	print("date-specifiers-match-fields " .. P.num(Moment) .. " " .. (if #Wrong == 0 then "all" else table.concat(Wrong, " ")))
end
-- zero padding as the examples show it: "%m" 02, "%j" 043, "%I" 02
print("date-padding " .. P.nums(#os.date("%m", Example), #os.date("%j", Example), #os.date("%I", Example)))

-- difftime: the seconds from t1 to t2, t2 - t1
print("difftime " .. P.num(os.difftime(10, 4)))
print("difftime-negative " .. P.num(os.difftime(4, 10)))
print("difftime-same " .. P.num(os.difftime(Example, Example)))
print("difftime-example " .. P.num(os.difftime(Example, 0)))

-- time: an integer count of seconds since the epoch; a table like os.date's gives the seconds to that time
local Time = os.time()
print("time-integer " .. tostring(Integer(Time)) .. " positive " .. tostring(Time > 0))
print("time-epoch-table " .. P.num(os.time({ year = 1970, month = 1, day = 1, hour = 0, min = 0, sec = 0 })))
print("time-example-table " .. P.num(os.time({ year = 2024, month = 2, day = 12, hour = 22, min = 14, sec = 35 })))
print("time-day-two " .. P.num(os.time({ year = 1970, month = 1, day = 2, hour = 0, min = 0, sec = 0 })))
print("time-date-roundtrip " .. P.num(os.time(os.date("!*t", Example))))
print("time-now-roundtrip " .. tostring(math.abs(os.time(os.date("!*t")) - os.time()) <= 1))
-- not counted (only type, existence, no-error or a read-back): os.clock
