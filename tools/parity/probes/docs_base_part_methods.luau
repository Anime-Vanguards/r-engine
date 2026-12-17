-- BasePart's methods as Roblox's reference states them (expected/docs_base_part_methods.txt names the page):
-- AngularAccelerationToTorque gives a vector of infinity, and TorqueToAngularAcceleration (0, 0, 0), for a part outside
-- Workspace or an anchored one; the two are inverses, and angVelocity defaults to (0, 0, 0);
-- GetClosestPointOnSurface returns a point inside the part as-is and the nearest surface point of a block otherwise;
-- BindToCollisionSummaries throws for a nil callback or a part outside Workspace, returns an RBXScriptConnection, and
-- destroying the part disconnects it (the summaries: loopback/docs_collision_summaries.luau); Resize grows or shrinks the given side and returns a boolean
-- members: BasePart:AngularAccelerationToTorque, BasePart:TorqueToAngularAcceleration, BasePart:GetClosestPointOnSurface
-- members: BasePart:Resize
local function F(Value)
	if math.abs(Value) < 5e-6 then
		return "0.00000"
	end
	return string.format("%.5f", Value)
end
local function Show(Vector)
	return F(Vector.X) .. " " .. F(Vector.Y) .. " " .. F(Vector.Z)
end
local function Ok(Function, ...)
	return if pcall(Function, ...) then "ok" else "error"
end

local Holder = Instance.new("Model")
Holder.Parent = workspace

-- "If the part is not a descendant of Workspace, this method returns a vector of infinity"; TorqueToAngularAcceleration
-- "If the part is not a descendant of Workspace, returns (0, 0, 0)"
local Loose = Instance.new("Part")
Loose.Size = Vector3.new(2, 3, 4)
local Torque = Loose:AngularAccelerationToTorque(Vector3.new(1, 2, 3))
print("torque-outside " .. typeof(Torque) .. " " .. P.nums(Torque.X, Torque.Y, Torque.Z))
print("accel-outside " .. Show(Loose:TorqueToAngularAcceleration(Vector3.new(1, 2, 3))))

-- "If the assembly is anchored, it similarly returns a vector of infinity" / "returns (0, 0, 0)"
local Anchored = Instance.new("Part")
Anchored.Anchored = true
Anchored.Size = Vector3.new(2, 3, 4)
Anchored.CFrame = CFrame.new(0, 500, 0)
Anchored.Parent = Holder
Torque = Anchored:AngularAccelerationToTorque(Vector3.new(1, 2, 3))
print("torque-anchored " .. P.nums(Torque.X, Torque.Y, Torque.Z))
print("accel-anchored " .. Show(Anchored:TorqueToAngularAcceleration(Vector3.new(1, 2, 3))))

-- "This is the inverse of AngularAccelerationToTorque()", with and without gyroscopic terms; angVelocity defaults to 0
local Free = Instance.new("Part")
Free.Anchored = false
Free.Size = Vector3.new(2, 3, 4)
Free.CFrame = CFrame.new(20, 500, 0) * CFrame.Angles(0.3, 0.2, 0.1)
Free.Parent = Holder
local Alpha = Vector3.new(1, -2, 3)
local Omega = Vector3.new(0.5, 1, -1.5)
Torque = Free:AngularAccelerationToTorque(Alpha)
print("torque-finite " .. tostring(Torque.Magnitude < math.huge and Torque.Magnitude > 0))
print("torque-default-omega " .. tostring(Torque:FuzzyEq(Free:AngularAccelerationToTorque(Alpha, Vector3.zero))))
print("inverse " .. Show(Free:TorqueToAngularAcceleration(Torque)))
print("accel-default-omega " .. tostring(Free:TorqueToAngularAcceleration(Torque):FuzzyEq(Free:TorqueToAngularAcceleration(Torque, Vector3.zero))))
local GyroTorque = Free:AngularAccelerationToTorque(Alpha, Omega)
print("inverse-gyro " .. Show(Free:TorqueToAngularAcceleration(GyroTorque, Omega)))
print("zero-accel-zero-omega " .. Show(Free:AngularAccelerationToTorque(Vector3.zero)))

-- GetClosestPointOnSurface: "If the provided position is inside the part, it is returned as-is"
local Block = Instance.new("Part")
Block.Anchored = true
Block.Size = Vector3.new(4, 4, 4)
Block.CFrame = CFrame.new(0, 300, 0)
Block.Parent = Holder
local Point = Block:GetClosestPointOnSurface(Vector3.new(0.5, 300.25, -0.5))
print("closest-inside " .. typeof(Point) .. " " .. Show(Point))
-- the closest point on a 4 x 4 x 4 block's surface
print("closest-face " .. Show(Block:GetClosestPointOnSurface(Vector3.new(10, 300, 0))))
print("closest-face-offset " .. Show(Block:GetClosestPointOnSurface(Vector3.new(1, 300.5, -9))))
print("closest-corner " .. Show(Block:GetClosestPointOnSurface(Vector3.new(10, 310, 10))))

-- BindToCollisionSummaries: "Throws an error if callback is nil, or if the part is not a descendant of Workspace"
print("bind-nil " .. Ok(function()
	return Block:BindToCollisionSummaries(nil)
end))
print("bind-outside " .. Ok(function()
	return Loose:BindToCollisionSummaries(function() end)
end))
local Connection = Block:BindToCollisionSummaries(function() end)
print("bind-returns " .. typeof(Connection) .. " " .. tostring(Connection.Connected))
Connection:Disconnect()
print("bind-disconnect " .. tostring(Connection.Connected))
-- "Destroying the part disconnects its subscriptions"
local Doomed = Instance.new("Part")
Doomed.Anchored = true
Doomed.CFrame = CFrame.new(0, 600, 0)
Doomed.Parent = Holder
local DoomedConnection = Doomed:BindToCollisionSummaries(function() end)
Doomed:Destroy()
P.sync()
print("bind-destroyed " .. tostring(DoomedConnection.Connected))

-- Resize: grows/shrinks the given side by deltaAmount, returns "Whether the part is resized" (a boolean)
local Sized = Instance.new("Part")
Sized.Size = Vector3.new(4, 1, 2)
local Resized = Sized:Resize(Enum.NormalId.Top, 1)
print("resize-top " .. typeof(Resized) .. " " .. P.nums(Sized.Size.X, Sized.Size.Y, Sized.Size.Z))
Sized:Resize(Enum.NormalId.Right, 2)
print("resize-right " .. P.nums(Sized.Size.X, Sized.Size.Y, Sized.Size.Z))
Sized:Resize(Enum.NormalId.Back, -1)
print("resize-shrink " .. P.nums(Sized.Size.X, Sized.Size.Y, Sized.Size.Z))

Holder:Destroy()
