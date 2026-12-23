-- How far a part must be moved while its WeldConstraint is off for the constraint to hold it at the new place when it's switched on
-- again (src/world/joints.rs derive_weld): nearer than that it goes back to where it was. By the offset's length, along and across
-- it, and turned; and whether the same holds for a constraint whose Part1 is set again
P.sync()
workspace.Gravity = 0
local function Part(At, Anchored)
	local Made = Instance.new("Part")
	Made.Anchored = Anchored
	Made.Size = Vector3.one
	Made.CanCollide = false
	Made.CFrame = At
	Made.Parent = workspace
	return Made
end
-- (the least move that is kept, found by halving; "back" and "stays" for the ends of the search)
local function Least(Offset, Move, Again, Turned)
	local function Stays(By)
		local A = Part(CFrame.identity, true)
		local B = Part(Offset, false)
		local Joint = Instance.new("WeldConstraint")
		Joint.Part0, Joint.Part1 = A, B
		Joint.Parent = A
		local Was = B.CFrame
		if Again == "Enabled" then
			Joint.Enabled = false
		else
			Joint.Part1 = nil
		end
		B.CFrame = Was * Move(By)
		local Put = B.CFrame
		if Again == "Enabled" then
			Joint.Enabled = true
		else
			Joint.Part1 = B
		end
		local Now = B.CFrame
		A:Destroy()
		B:Destroy()
		return if Put == Was then "unmoved" elseif Now == Was then "back" elseif Now == Put then "stays" else "elsewhere"
	end
	local Low, High = 1e-9, 0.1
	local Ends = Stays(Low) .. " " .. Stays(High)
	for _ = 1, 40 do
		local Middle = math.sqrt(Low * High)
		if Stays(Middle) == "stays" then
			High = Middle
		else
			Low = Middle
		end
	end
	return Ends .. ", from " .. string.format("%.4g", High)
end
for _, Again in { "Enabled", "Part1" } do
	for _, Offset in { 0, 0.5, 1, 3, 10, 40 } do
		print(Again, Offset, "along", Least(CFrame.new(Offset, 0, 0), function(By) return CFrame.new(By, 0, 0) end, Again))
		print(Again, Offset, "across", Least(CFrame.new(Offset, 0, 0), function(By) return CFrame.new(0, By, 0) end, Again))
		print(Again, Offset, "both", Least(CFrame.new(Offset, 0, 0), function(By) return CFrame.new(By, By, By) end, Again))
	end
	print(Again, "turned about X", Least(CFrame.new(3, 0, 0), function(By) return CFrame.Angles(By, 0, 0) end, Again))
	print(Again, "turned about Z", Least(CFrame.new(3, 0, 0), function(By) return CFrame.Angles(0, 0, By) end, Again))
	print(Again, "turned three ways", Least(CFrame.new(3, 0, 0), function(By) return CFrame.Angles(By, By, By) end, Again))
end
