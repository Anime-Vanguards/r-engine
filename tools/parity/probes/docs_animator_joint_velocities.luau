-- Animator:ApplyJointVelocities as Roblox's reference states it (expected/docs_animator_joint_velocities.txt names the page),
-- on an unanchored two-part rig of its own (a HumanoidRootPart and a LowerTorso joined by a Motor6D named Root, under an
-- AnimationController) playing an asset that moves the LowerTorso joint (Roblox's R15 idle by URL; parity runs play its
-- stand-in, tools/parity/animations). The page: "This method doesn't apply velocities for a given joint if both of the joint's
-- parts are currently part of the same assembly; for example, if they are still connected directly or indirectly by motors or
-- welds", so while the Root motor joins them, or a weld does with the motor disabled, the LowerTorso's velocities stay as they
-- were. "You must disable or otherwise remove the rigid joints from the assembly before calling this method" and "Removing the
-- joints from the DataModel before calling this method is supported": with the motor disabled, and with it out of the DataModel,
-- the method "computes relative velocities between the parts and applies them to Motor6D.Part1" (the LowerTorso, its velocities
-- set to zero just before the call, reads a velocity that is not zero after it). The parameter is "An array of Motor6D instances
-- to compute and apply velocities for.": a lone Motor6D and an array of a part raise. Nothing yields between a call and its
-- reads, so the rig's fall under gravity (its parts cannot collide) changes nothing a line reads; only booleans are printed, as
-- the page gives no numbers.
-- members: Animator:ApplyJointVelocities
local function Part(Name, Size, Place, Parent)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Size = Size
	Made.CFrame = CFrame.new(Place)
	Made.CanCollide = false
	Made.Parent = Parent
	return Made
end
local Model = Instance.new("Model")
Model.Name = "JointVelocityRig"
local Root = Part("HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(0, 400, 0), Model)
local Lower = Part("LowerTorso", Vector3.new(2, 0.4, 1), Vector3.new(0, 399.2, 0), Model)
Model.PrimaryPart = Root
local Joint = Instance.new("Motor6D")
Joint.Name = "Root"
Joint.Part0, Joint.Part1 = Root, Lower
Joint.C0 = CFrame.new(0, -1, 0)
Joint.C1 = CFrame.new(0, -0.2, 0)
Joint.Parent = Lower
local Controller = Instance.new("AnimationController")
Controller.Parent = Model
local Animator = Instance.new("Animator")
Animator.Parent = Controller
Model.Parent = workspace
local Animation = Instance.new("Animation")
Animation.AnimationId = "http://www.roblox.com/asset/?id=507766666"
local Track = Animator:LoadAnimation(Animation)
Track:Play(0)
-- (the asset arrives, then the track plays a while)
local Waited = 0
while Track.Length == 0 and Waited < 10 do
	Waited += task.wait(0.1)
end
task.wait(0.5)

local function Motion()
	return Lower.AssemblyLinearVelocity, Lower.AssemblyAngularVelocity
end
local function Unchanged()
	local Velocity, Spin = Motion()
	Animator:ApplyJointVelocities({ Joint })
	local After, AfterSpin = Motion()
	return After == Velocity and AfterSpin == Spin
end
local function Applied()
	Lower.AssemblyLinearVelocity = Vector3.zero
	Lower.AssemblyAngularVelocity = Vector3.zero
	Animator:ApplyJointVelocities({ Joint })
	local Velocity, Spin = Motion()
	return Velocity.Magnitude > 0 or Spin.Magnitude > 0
end

-- joined by the motor: the same assembly
print("joined-unchanged " .. tostring(Unchanged()))
-- the motor disabled, a weld joining them instead: still the same assembly
Joint.Enabled = false
local Weld = Instance.new("WeldConstraint")
Weld.Part0, Weld.Part1 = Root, Lower
Weld.Parent = Root
print("welded-unchanged " .. tostring(Unchanged()))
-- the weld gone, the motor still disabled: two assemblies
Weld:Destroy()
print("disabled-applies " .. tostring(Applied()))
-- the motor enabled again but out of the DataModel
Joint.Enabled = true
Joint.Parent = nil
print("removed-applies " .. tostring(Applied()))
-- "An array of Motor6D instances"
print("non-array-raises " .. tostring(not pcall(Animator.ApplyJointVelocities, Animator, Joint)))
print("non-motor-raises " .. tostring(not pcall(Animator.ApplyJointVelocities, Animator, { Lower })))
Track:Stop(0)
Model:Destroy()
