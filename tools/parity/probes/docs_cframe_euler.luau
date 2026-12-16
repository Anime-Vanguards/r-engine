-- CFrame's Euler-angle constructors and readers as Roblox's reference states them (expected/docs_cframe_euler.txt names
-- the CFrame and RotationOrder pages): the pages' examples (30, 45 and 60 degrees back out of ToEulerAnglesXYZ and
-- ToEulerAnglesYXZ), fromEulerAngles' XYZ default and each RotationOrder as the product of single-axis rotations in that
-- order, Angles as fromEulerAnglesXYZ, fromOrientation as fromEulerAnglesYXZ, ToEulerAngles' XYZ default, ToOrientation
-- as ToEulerAnglesYXZ, and round trips through every order away from gimbal lock
-- members: CFrame.fromEulerAngles, CFrame.fromEulerAnglesXYZ, CFrame.fromEulerAnglesYXZ, CFrame.Angles, CFrame.fromOrientation
-- members: CFrame:ToEulerAngles, CFrame:ToEulerAnglesXYZ, CFrame:ToEulerAnglesYXZ, CFrame:ToOrientation
local function Line(Label, Function)
	local Ok, Text = pcall(Function)
	print(Label .. " " .. (if Ok then Text else "error " .. P.err(Text)))
end
local function F(Value)
	if Value ~= Value or Value == math.huge or Value == -math.huge then
		return P.num(Value)
	end
	local Text = string.format("%.5f", Value)
	return if Text == "-0.00000" then "0.00000" else Text
end
local function Angles(X, Y, Zr)
	return F(X) .. " " .. F(Y) .. " " .. F(Zr)
end
-- whether two CFrames' twelve components agree within 1e-5
local function Same(A, B)
	local First = table.pack(A:GetComponents())
	local Second = table.pack(B:GetComponents())
	for Index = 1, 12 do
		if math.abs(First[Index] - Second[Index]) > 1e-5 then
			return "false"
		end
	end
	return "true"
end
local Rx, Ry, Rz = 0.3, -0.4, 0.5
local X = CFrame.fromEulerAngles(Rx, 0, 0)
local Y = CFrame.fromEulerAngles(0, Ry, 0)
local Zc = CFrame.fromEulerAngles(0, 0, Rz)

-- the page's example for fromEulerAngles and fromEulerAnglesXYZ: "rx: 30.00, ry: 45.00, rz: 60.00"
Line("example-xyz", function()
	local rx, ry, rz = math.rad(30), math.rad(45), math.rad(60)
	local cframe = CFrame.fromEulerAngles(rx, 0, 0) * CFrame.fromEulerAngles(0, ry, 0) * CFrame.fromEulerAngles(0, 0, rz)
	local rx_out, ry_out, rz_out = cframe:ToEulerAnglesXYZ()
	return string.format("rx: %.2f, ry: %.2f, rz: %.2f", math.deg(rx_out), math.deg(ry_out), math.deg(rz_out))
end)
-- the page's example for fromEulerAnglesYXZ: "rx: 30.00, ry: 45.00, rz: 60.00"
Line("example-yxz", function()
	local rx, ry, rz = math.rad(30), math.rad(45), math.rad(60)
	local cframe = CFrame.fromEulerAngles(0, ry, 0) * CFrame.fromEulerAngles(rx, 0, 0) * CFrame.fromEulerAngles(0, 0, rz)
	local rx_out, ry_out, rz_out = cframe:ToEulerAnglesYXZ()
	return string.format("rx: %.2f, ry: %.2f, rz: %.2f", math.deg(rx_out), math.deg(ry_out), math.deg(rz_out))
end)
-- "Rotations are applied in the optional Enum.RotationOrder with a default of XYZ"; the RotationOrder page's cube example
-- applies X, then Y, then Z, each on the right
Line("default-is-xyz", function()
	return Same(CFrame.fromEulerAngles(Rx, Ry, Rz), CFrame.fromEulerAngles(Rx, Ry, Rz, Enum.RotationOrder.XYZ))
end)
Line("order-xyz", function()
	return Same(CFrame.fromEulerAngles(Rx, Ry, Rz, Enum.RotationOrder.XYZ), X * Y * Zc)
end)
Line("order-xzy", function()
	return Same(CFrame.fromEulerAngles(Rx, Ry, Rz, Enum.RotationOrder.XZY), X * Zc * Y)
end)
Line("order-yzx", function()
	return Same(CFrame.fromEulerAngles(Rx, Ry, Rz, Enum.RotationOrder.YZX), Y * Zc * X)
end)
Line("order-yxz", function()
	return Same(CFrame.fromEulerAngles(Rx, Ry, Rz, Enum.RotationOrder.YXZ), Y * X * Zc)
end)
Line("order-zxy", function()
	return Same(CFrame.fromEulerAngles(Rx, Ry, Rz, Enum.RotationOrder.ZXY), Zc * X * Y)
end)
Line("order-zyx", function()
	return Same(CFrame.fromEulerAngles(Rx, Ry, Rz, Enum.RotationOrder.ZYX), Zc * Y * X)
end)
-- fromEulerAnglesXYZ uses Enum.RotationOrder.XYZ, fromEulerAnglesYXZ Enum.RotationOrder.YXZ
Line("xyz-is-order-xyz", function()
	return Same(CFrame.fromEulerAnglesXYZ(Rx, Ry, Rz), X * Y * Zc)
end)
Line("yxz-is-order-yxz", function()
	return Same(CFrame.fromEulerAnglesYXZ(Rx, Ry, Rz), Y * X * Zc)
end)
-- "Equivalent to fromEulerAnglesXYZ()" and "Equivalent to fromEulerAnglesYXZ()"
Line("angles-is-xyz", function()
	return Same(CFrame.Angles(Rx, Ry, Rz), CFrame.fromEulerAnglesXYZ(Rx, Ry, Rz))
end)
Line("orientation-is-yxz", function()
	return Same(CFrame.fromOrientation(Rx, Ry, Rz), CFrame.fromEulerAnglesYXZ(Rx, Ry, Rz))
end)
Line("xyz-differs-from-yxz", function()
	return Same(CFrame.fromEulerAnglesXYZ(Rx, Ry, Rz), CFrame.fromEulerAnglesYXZ(Rx, Ry, Rz))
end)
Line("euler-no-translation", function()
	local Frame = CFrame.fromEulerAngles(Rx, Ry, Rz)
	return Angles(Frame.X, Frame.Y, Frame.Z)
end)
-- "Returns approximate angles that could be used to generate the CFrame"
Line("to-xyz", function()
	return Angles(CFrame.fromEulerAnglesXYZ(Rx, Ry, Rz):ToEulerAnglesXYZ())
end)
Line("to-yxz", function()
	return Angles(CFrame.fromEulerAnglesYXZ(Rx, Ry, Rz):ToEulerAnglesYXZ())
end)
Line("to-orientation", function()
	return Angles(CFrame.fromOrientation(Rx, Ry, Rz):ToOrientation())
end)
-- "If you don't provide order, the method uses Enum.RotationOrder.XYZ"
Line("to-euler-default", function()
	return Angles(CFrame.fromEulerAnglesXYZ(Rx, Ry, Rz):ToEulerAngles())
end)
for _, Order in { "XYZ", "XZY", "YZX", "YXZ", "ZXY", "ZYX" } do
	Line("round-trip-" .. Order, function()
		local Item = Enum.RotationOrder[Order]
		return Angles(CFrame.fromEulerAngles(Rx, Ry, Rz, Item):ToEulerAngles(Item))
	end)
end
-- "Equivalent to CFrame:ToEulerAnglesYXZ()"
Line("orientation-equals-yxz", function()
	local Frame = CFrame.fromAxisAngle(Vector3.new(1, -2, 3), 0.9)
	local A1, B1, C1 = Frame:ToOrientation()
	local A2, B2, C2 = Frame:ToEulerAnglesYXZ()
	return tostring(A1 == A2 and B1 == B2 and C1 == C2)
end)
Line("identity-angles", function()
	return Angles(CFrame.identity:ToEulerAnglesXYZ()) .. " / " .. Angles(CFrame.identity:ToEulerAnglesYXZ())
end)
Line("position-ignored", function()
	return Angles((CFrame.new(5, 6, 7) * CFrame.fromEulerAnglesXYZ(Rx, Ry, Rz)):ToEulerAnglesXYZ())
end)
