-- HumanoidDescription's BodyTypeScale and ProportionScale as Roblox's reference states them
-- (expected/docs_humanoid_description_conflict.txt names the page): clamped to 0 to 1. Kept apart because an older measurement kept
-- by r-engine's tests disagrees (description_scales.luau: 2 and -1 stay as written), until Studio is recorded
-- members: HumanoidDescription.BodyTypeScale, HumanoidDescription.ProportionScale
local Description = Instance.new("HumanoidDescription")

-- "Values outside the range of 0 to 1 are clamped."
for _, Name in { "BodyTypeScale", "ProportionScale" } do
	local Key = Name == "BodyTypeScale" and "body-type" or "proportion"
	Description[Name] = 0.25
	print(Key .. " " .. P.num(Description[Name]))
	Description[Name] = 1.5
	print(Key .. "-above " .. P.num(Description[Name]))
	Description[Name] = -0.5
	print(Key .. "-below " .. P.num(Description[Name]))
	Description[Name] = 1
	print(Key .. "-one " .. P.num(Description[Name]))
end
