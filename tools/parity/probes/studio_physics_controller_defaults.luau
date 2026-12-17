-- parity: physics=on
-- What a new ControllerManager and its controllers and sensor read.
local function Try(Name, Work)
	local Good, Why = pcall(Work)
	if not Good then
		print(Name, "error:", Why)
	end
end
for _, Entry in {
	{ "ControllerManager", "BaseMoveSpeed", "BaseTurnSpeed", "MovingDirection", "FacingDirection", "UpDirection", "ActiveController", "RootPart" },
	{ "GroundController", "Active", "MoveSpeedFactor", "AccelerationTime", "DecelerationTime", "AccelerationLean", "DecelerationLean", "Friction", "FrictionWeight", "GroundOffset", "StandForce", "StandSpeed", "TurnSpeedFactor", "BalanceMaxTorque", "BalanceSpeed", "BalanceRigidityEnabled" },
	{ "AirController", "Active", "MoveSpeedFactor", "MoveMaxForce", "MaintainLinearMomentum", "MaintainAngularMomentum", "TurnMaxTorque", "TurnSpeedFactor", "BalanceMaxTorque", "BalanceSpeed", "BalanceRigidityEnabled" },
	{ "ClimbController", "Active", "MoveSpeedFactor", "MoveMaxForce", "AccelerationTime", "BalanceMaxTorque", "BalanceSpeed", "BalanceRigidityEnabled" },
	{ "SwimController", "Active", "MoveSpeedFactor", "AccelerationTime", "PitchMaxTorque", "PitchSpeedFactor", "RollMaxTorque", "RollSpeedFactor" },
	{ "ControllerPartSensor", "SearchDistance", "SensorMode", "UpdateType", "LadderSearchHeight", "LadderSearchOffset", "SensedPart", "HitNormal", "HitFrame", "SensedMaterial" },
} do
	local Made = Instance.new(Entry[1])
	for Index = 2, #Entry do
		Try(`{Entry[1]}.{Entry[Index]}`, function()
			print(`{Entry[1]}.{Entry[Index]}`, Made[Entry[Index]])
		end)
	end
end
print("done")
