-- parity: physics=on
-- What AlignOrientation's PrimaryAxis and SecondaryAxis read after writes in either order, and after axes that are short, parallel or not unit.
local function Num(Value, Digits)
	local Text = string.format("%." .. (Digits or 2) .. "f", Value)
	return if tonumber(Text) == 0 then "0" else Text
end
local function Vec(Value, Digits)
	return Num(Value.X, Digits) .. " " .. Num(Value.Y, Digits) .. " " .. Num(Value.Z, Digits)
end
local Wanted = CFrame.Angles(0.4, 0.8, -0.3)
local function Axes(Name, Work)
	local Made = Instance.new("AlignOrientation")
	Made.Mode = Enum.OrientationAlignmentMode.OneAttachment
	Work(Made)
	print(`{Name}: PrimaryAxis {Vec(Made.PrimaryAxis, 4)}, SecondaryAxis {Vec(Made.SecondaryAxis, 4)}, their dot {Num(Made.PrimaryAxis:Dot(Made.SecondaryAxis), 4)}`)
end
print(`the axes written: X {Vec(Wanted.XVector, 4)}, Y {Vec(Wanted.YVector, 4)}`)
Axes("a new AlignOrientation", function() end)
Axes("PrimaryAxis then SecondaryAxis", function(Made)
	Made.PrimaryAxis = Wanted.XVector
	Made.SecondaryAxis = Wanted.YVector
end)
Axes("SecondaryAxis then PrimaryAxis", function(Made)
	Made.SecondaryAxis = Wanted.YVector
	Made.PrimaryAxis = Wanted.XVector
end)
Axes("PrimaryAxis alone", function(Made)
	Made.PrimaryAxis = Wanted.XVector
end)
Axes("SecondaryAxis alone", function(Made)
	Made.SecondaryAxis = Wanted.YVector
end)
Axes("SecondaryAxis, then PrimaryAxis written the value it has", function(Made)
	Made.SecondaryAxis = Wanted.YVector
	Made.PrimaryAxis = Vector3.xAxis
end)
Axes("SecondaryAxis, then PrimaryAxis 2 0 0", function(Made)
	Made.SecondaryAxis = Wanted.YVector
	Made.PrimaryAxis = Vector3.new(2, 0, 0)
end)
Axes("PrimaryAxis 0 3 0", function(Made)
	Made.PrimaryAxis = Vector3.new(0, 3, 0)
end)
Axes("PrimaryAxis 0 -3 0", function(Made)
	Made.PrimaryAxis = Vector3.new(0, -3, 0)
end)
Axes("PrimaryAxis 0 0 1", function(Made)
	Made.PrimaryAxis = Vector3.new(0, 0, 1)
end)
Axes("PrimaryAxis -1 0 0", function(Made)
	Made.PrimaryAxis = Vector3.new(-1, 0, 0)
end)
Axes("PrimaryAxis 1 1 0", function(Made)
	Made.PrimaryAxis = Vector3.new(1, 1, 0)
end)
Axes("SecondaryAxis 2 0 0", function(Made)
	Made.SecondaryAxis = Vector3.new(2, 0, 0)
end)
Axes("SecondaryAxis 1 1 0", function(Made)
	Made.SecondaryAxis = Vector3.new(1, 1, 0)
end)
Axes("SecondaryAxis 0 0 -4", function(Made)
	Made.SecondaryAxis = Vector3.new(0, 0, -4)
end)
Axes("PrimaryAxis 0 0 0", function(Made)
	Made.PrimaryAxis = Vector3.zero
end)
Axes("SecondaryAxis 0 0 0", function(Made)
	Made.SecondaryAxis = Vector3.zero
end)
Axes("PrimaryAxis 0 0.00005 0", function(Made)
	Made.PrimaryAxis = Vector3.new(0, 0.00005, 0)
end)
Axes("PrimaryAxis 0 0.0002 0", function(Made)
	Made.PrimaryAxis = Vector3.new(0, 0.0002, 0)
end)
Axes("CFrame, then PrimaryAxis 0 0 1", function(Made)
	Made.CFrame = Wanted
	Made.PrimaryAxis = Vector3.new(0, 0, 1)
end)
Axes("PrimaryAxis and SecondaryAxis, then the CFrame read back", function(Made)
	Made.PrimaryAxis = Wanted.XVector
	Made.SecondaryAxis = Wanted.YVector
	print(`the CFrame's ZVector then: {Vec(Made.CFrame.ZVector, 4)}, written {Vec(Wanted.ZVector, 4)}`)
end)
print("done")
