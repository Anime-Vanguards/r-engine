-- Lighting's clock where its reference page gives no exact value: the TimeOfDay text after ClockTime, TimeOfDay and
-- SetMinutesAfterMidnight writes (in range, past 24 hours, negative, fractional), malformed TimeOfDay strings,
-- GetMinutesAfterMidnight exactly, the sun and moon directions at fixed latitudes and times, and how many times
-- LightingChanged fires for one change
-- members: Lighting.ClockTime, Lighting.TimeOfDay, Lighting:GetMinutesAfterMidnight, Lighting:SetMinutesAfterMidnight
-- members: Lighting:GetSunDirection, Lighting:GetMoonDirection, Lighting.GeographicLatitude, Lighting.LightingChanged
local Lighting = game:GetService("Lighting")
local function R(X)
	-- no signed zeros: a component within rounding of 0 prints as 0
	return string.format("%.5f", if math.abs(X) < 5e-6 then 0 else X)
end
local function V(Vector)
	return R(Vector.X) .. " " .. R(Vector.Y) .. " " .. R(Vector.Z)
end
local function State(Label)
	print(Label .. " clock " .. P.f32(Lighting.ClockTime) .. " text " .. Lighting.TimeOfDay .. " minutes " .. P.num(Lighting:GetMinutesAfterMidnight()))
end
for _, Value in { 0, 6.25, 14.5, 23.999, 24, 25.5, -1, 1e-3 } do
	local Ok, Message = pcall(function()
		Lighting.ClockTime = Value
	end)
	if Ok then
		State("clocktime " .. P.num(Value))
	else
		print("clocktime " .. P.num(Value) .. " error " .. P.err(Message))
	end
end
for _, Text in { "11:00", "21:30", "7:5", "07:05:09", "24:00", "25:00", "12", "", "abc", "-1:00", "12:60" } do
	Lighting.ClockTime = 3
	local Ok, Message = pcall(function()
		Lighting.TimeOfDay = Text
	end)
	if Ok then
		State("timeofday " .. string.format("%q", Text))
	else
		print("timeofday " .. string.format("%q", Text) .. " error " .. P.err(Message))
	end
end
for _, Minutes in { 0, 90, 600, 870.5, 1440, 1500, 3000, -60 } do
	local Ok, Message = pcall(function()
		Lighting:SetMinutesAfterMidnight(Minutes)
	end)
	if Ok then
		State("set-minutes " .. P.num(Minutes))
	else
		print("set-minutes " .. P.num(Minutes) .. " error " .. P.err(Message))
	end
end
for _, Latitude in { 0, 41.733299255371094, -60 } do
	Lighting.GeographicLatitude = Latitude
	for _, Clock in { 0, 6, 12, 18 } do
		Lighting.ClockTime = Clock
		print("lat " .. P.f32(Latitude) .. " clock " .. Clock .. " sun " .. V(Lighting:GetSunDirection()) .. " moon " .. V(Lighting:GetMoonDirection()))
	end
end

P.sync()
local Count = 0
Lighting.LightingChanged:Connect(function()
	Count += 1
end)
for _, Case in {
	{ "Brightness", 2.5 },
	{ "ClockTime", 9 },
	{ "Ambient", Color3.new(0.25, 0.25, 0.25) },
	{ "ExposureCompensation", 1 },
	{ "GeographicLatitude", 10 },
	{ "Brightness", 2.5 },
} do
	Count = 0
	;(Lighting :: any)[Case[1]] = Case[2]
	P.sync()
	print("changed-count " .. Case[1] .. " " .. Count)
end
Count = 0
Lighting.Brightness = 1
Lighting.Brightness = 2
Lighting.Brightness = 3
P.sync()
print("changed-count three-writes " .. Count)
