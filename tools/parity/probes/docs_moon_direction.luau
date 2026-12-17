-- Lighting:GetMoonDirection as Roblox's reference states it (expected/docs_moon_direction.txt names the page): the direction of the
-- moon, which "will continue to point towards the moon below the horizon" once it has set
-- members: Lighting:GetMoonDirection
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Lighting = game:GetService("Lighting")
for _, Time in { 0, 12 } do
	Show(`at {Time}`, function()
		Lighting.ClockTime = Time
		local Moon = Lighting:GetMoonDirection()
		return `a direction {math.abs(Moon.Magnitude - 1) < 1e-3}, above the horizon {Moon.Y > 0}`
	end)
end
