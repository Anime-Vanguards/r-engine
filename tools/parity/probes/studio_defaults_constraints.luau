-- What every documented property of a new instance reads, for Studio to record (Roblox's reference states few of these defaults):
-- one line per class and property, its own and those it inherits. A class or property Studio does not have says so.
-- Classes and properties: the reference's, creator-docs 998990ac, without what a game script may not read.
local Properties = {
	AlignOrientation = "AlignType CFrame LookAtPosition MaxAngularVelocity MaxTorque Mode PrimaryAxis PrimaryAxisOnly ReactionTorqueEnabled"
		.. " Responsiveness RigidityEnabled SecondaryAxis",
	AlignPosition = "ApplyAtCenterOfMass ForceLimitMode ForceRelativeTo MaxAxesForce MaxForce MaxVelocity Mode Position"
		.. " ReactionForceEnabled Responsiveness RigidityEnabled",
	AngularVelocity = "AngularVelocity MaxTorque ReactionTorqueEnabled RelativeTo",
	AnimationConstraint = "AngularDamping AngularStrength IsKinematic LinearDamping LinearStrength MaxForce MaxTorque Transform",
	BallSocketConstraint = "LimitsEnabled MaxFrictionTorque Radius Restitution TwistLimitsEnabled TwistLowerAngle TwistUpperAngle UpperAngle",
	BodyAngularVelocity = "AngularVelocity MaxTorque P angularvelocity maxTorque",
	BodyForce = "Force force",
	BodyGyro = "CFrame D MaxTorque P cframe maxTorque",
	BodyPosition = "D MaxForce P Position maxForce position",
	BodyThrust = "Force Location force location",
	BodyVelocity = "MaxForce P Velocity maxForce velocity",
	Constraint = "Active Attachment0 Attachment1 Color Enabled Visible",
	CylindricalConstraint = "AngularActuatorType AngularLimitsEnabled AngularResponsiveness AngularRestitution AngularSpeed AngularVelocity"
		.. " CurrentAngle InclinationAngle LowerAngle MotorMaxAngularAcceleration MotorMaxTorque RotationAxisVisible"
		.. " ServoMaxTorque SoftlockAngularServoUponReachingTarget TargetAngle UpperAngle WorldRotationAxis",
	HingeConstraint = "ActuatorType AngularResponsiveness AngularSpeed AngularVelocity CurrentAngle LimitsEnabled LowerAngle"
		.. " MotorMaxAcceleration MotorMaxTorque Radius Restitution ServoMaxTorque SoftlockServoUponReachingTarget TargetAngle"
		.. " UpperAngle",
	LineForce = "ApplyAtCenterOfMass InverseSquareLaw Magnitude MaxForce ReactionForceEnabled",
	LinearVelocity = "ForceLimitMode ForceLimitsEnabled LineDirection LineVelocity MaxAxesForce MaxForce MaxPlanarAxesForce PlaneVelocity"
		.. " PrimaryTangentAxis ReactionForceEnabled RelativeTo SecondaryTangentAxis VectorVelocity VelocityConstraintMode",
	RocketPropulsion = "CartoonFactor MaxSpeed MaxThrust MaxTorque Target TargetOffset TargetRadius ThrustD ThrustP TurnD TurnP",
	RodConstraint = "CurrentDistance Length LimitAngle0 LimitAngle1 LimitsEnabled Thickness",
	RopeConstraint = "CurrentDistance Length Restitution Thickness WinchEnabled WinchForce WinchResponsiveness WinchSpeed WinchTarget",
	SlidingBallConstraint = "ActuatorType CurrentPosition LimitsEnabled LinearResponsiveness LowerLimit MotorMaxAcceleration MotorMaxForce"
		.. " Restitution ServoMaxForce Size SoftlockServoUponReachingTarget Speed TargetPosition UpperLimit Velocity",
	SpringConstraint = "Coils CurrentLength Damping FreeLength LimitsEnabled MaxForce MaxLength MinLength Radius Stiffness Thickness",
	Torque = "RelativeTo Torque",
	TorsionSpringConstraint = "Coils CurrentAngle Damping LimitsEnabled MaxAngle MaxTorque Radius Restitution Stiffness",
	UniversalConstraint = "LimitsEnabled MaxAngle Radius Restitution",
	VectorForce = "ApplyAtCenterOfMass Force RelativeTo",
}
-- { class, the classes its properties are from }
local Classes = {
	{ "AlignOrientation", "AlignOrientation Constraint" },
	{ "AlignPosition", "AlignPosition Constraint" },
	{ "AngularVelocity", "AngularVelocity Constraint" },
	{ "AnimationConstraint", "AnimationConstraint Constraint" },
	{ "BallSocketConstraint", "BallSocketConstraint Constraint" },
	{ "BodyAngularVelocity", "BodyAngularVelocity" },
	{ "BodyForce", "BodyForce" },
	{ "BodyGyro", "BodyGyro" },
	{ "BodyPosition", "BodyPosition" },
	{ "BodyThrust", "BodyThrust" },
	{ "BodyVelocity", "BodyVelocity" },
	{ "CylindricalConstraint", "CylindricalConstraint SlidingBallConstraint Constraint" },
	{ "HingeConstraint", "HingeConstraint Constraint" },
	{ "LineForce", "LineForce Constraint" },
	{ "LinearVelocity", "LinearVelocity Constraint" },
	{ "Plane", "Constraint" },
	{ "PlaneConstraint", "Constraint" },
	{ "PrismaticConstraint", "SlidingBallConstraint Constraint" },
	{ "RigidConstraint", "Constraint" },
	{ "RocketPropulsion", "RocketPropulsion" },
	{ "RodConstraint", "RodConstraint Constraint" },
	{ "RopeConstraint", "RopeConstraint Constraint" },
	{ "SpringConstraint", "SpringConstraint Constraint" },
	{ "Torque", "Torque Constraint" },
	{ "TorsionSpringConstraint", "TorsionSpringConstraint Constraint" },
	{ "UniversalConstraint", "UniversalConstraint Constraint" },
	{ "VectorForce", "VectorForce Constraint" },
}
local function Show(Value)
	local Type = typeof(Value)
	if Type == "number" then
		return string.format("%.6g", Value)
	elseif Type == "string" then
		return string.format("%q", Value)
	elseif Type == "Instance" then
		return Value.ClassName
	elseif Type == "Content" then
		return "Content " .. Value.SourceType.Name .. " " .. tostring(Value.Uri)
	elseif Type == "table" then
		return "table of " .. #Value
	end
	return Type .. " " .. tostring(Value)
end
for _, Class in Classes do
	local Made, Object = pcall(Instance.new, Class[1])
	if not Made then
		print(Class[1] .. " not creatable")
		continue
	end
	for Declaring in string.gmatch(Class[2], "%S+") do
		for Property in string.gmatch(Properties[Declaring], "%S+") do
			local Read, Value = pcall(function()
				return (Object :: any)[Property]
			end)
			print(Class[1] .. "." .. Property .. " " .. (if Read then Show(Value) else "not readable"))
		end
	end
	Object:Destroy()
end
