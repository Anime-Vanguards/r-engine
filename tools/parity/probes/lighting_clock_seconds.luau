-- The whole second Lighting.ClockTime sets, read back as TimeOfDay: ClockTime is a 32-bit float of hours, so an hour such as 12.28 lies
-- just beside its second and how the product is rounded decides which second it is.
-- members: Lighting.ClockTime, Lighting.TimeOfDay
-- hundredths: for the hour, the hundredths (as k of h + k / 100) that read a second before k * 36
-- seconds: for the hour, how many of its 3600 seconds written as s / 3600 read the second before, a checksum of which, and the first six
-- text: for the hour, how many of 25 times written as TimeOfDay "HH:MM:SS" read another time
-- ClockTime reads back as the second / 3600 in 32 bits: how many of the writes above it read otherwise after
local Lighting = game:GetService("Lighting")
local Single = buffer.create(4)
local Writes, Odd, OddClock = 0, 0, 0
local function Read()
	local H, M, S = string.match(Lighting.TimeOfDay, "^(%d+):(%d+):(%d+)$")
	local At = tonumber(H) * 3600 + tonumber(M) * 60 + tonumber(S)
	buffer.writef32(Single, 0, At / 3600)
	Writes += 1
	if Lighting.ClockTime ~= buffer.readf32(Single, 0) then
		OddClock += 1
	end
	return At
end
local function Second(Hours)
	Lighting.ClockTime = Hours
	return Read()
end
for Hour = 0, 23 do
	local Short = {}
	for K = 0, 99 do
		local Off = Second((Hour * 100 + K) / 100) - (Hour * 3600 + K * 36)
		if Off == -1 then
			table.insert(Short, tostring(K))
		elseif Off ~= 0 then
			Odd += 1
		end
	end
	print(`hundredths {Hour}: {table.concat(Short, " ")}`)
end
for Hour = 0, 23 do
	local Count, Sum, First = 0, 0, {}
	for S = 0, 3599 do
		local Off = Second((Hour * 3600 + S) / 3600) - (Hour * 3600 + S)
		if Off == -1 then
			Count += 1
			Sum = (Sum * 31 + S + 1) % 16777213
			if #First < 6 then
				table.insert(First, tostring(S))
			end
		elseif Off ~= 0 then
			Odd += 1
		end
	end
	print(`seconds {Hour}: {Count} {Sum} {table.concat(First, " ")}`)
end
for Hour = 0, 23 do
	local Other = 0
	for K = 0, 24 do
		local At = Hour * 3600 + (K * 144 + Hour) % 3600
		Lighting.TimeOfDay = string.format("%02d:%02d:%02d", Hour, At // 60 % 60, At % 60)
		if Read() ~= At then
			Other += 1
		end
	end
	print(`text {Hour}: {Other}`)
end
print(`neither the second nor the one before: {Odd}`)
print(`ClockTime other than the second / 3600: {OddClock} of {Writes}`)
for _, Hours in { 13.468, 16.153, 23.9999, 12.000416 } do
	Second(Hours)
	print(`{Hours}: {Lighting.TimeOfDay} {P.num(Lighting.ClockTime)}`)
end
