-- What every documented property of a new instance reads, for Studio to record (Roblox's reference states few of these defaults):
-- one line per class and property, its own and those it inherits. A class or property Studio does not have says so.
-- Classes and properties: the reference's, creator-docs 998990ac, without what a game script may not read.
local Properties = {
	BasePart = "Anchored AssemblyAngularVelocity AssemblyCenterOfMass AssemblyLinearVelocity AssemblyMass AssemblyRootPart"
		.. " AudioCanCollide BackSurface BottomSurface BrickColor CFrame CanCollide CanQuery CanTouch CastShadow CenterOfMass"
		.. " CollisionGroup CollisionGroupId Color CurrentPhysicalProperties CustomPhysicalProperties EnableFluidForces"
		.. " ExtentsCFrame ExtentsSize FrontSurface LeftSurface Locked Mass Massless Material MaterialVariant PivotOffset"
		.. " Reflectance ResizeIncrement ResizeableFaces RightSurface RootPriority Rotation Size SpecificGravity TopSurface"
		.. " Transparency brickColor",
	FlagStand = "TeamColor",
	FormFactorPart = "FormFactor",
	MeshPart = "DoubleSided MeshContent MeshId RenderFidelity TextureContent TextureID",
	Part = "Shape",
	PartOperation = "RenderFidelity SmoothingAngle TriangleCount UsePartColor",
	Seat = "Disabled Occupant",
	SkateboardPlatform = "Controller ControllingHumanoid Steer StickyWheels Throttle",
	SpawnLocation = "AllowTeamChangeOnTouch Duration Enabled Neutral TeamColor",
	TriangleMeshPart = "CollisionFidelity CollisionPrecision FluidFidelity MeshSize",
	TrussPart = "Style",
	VehicleSeat = "AreHingesDetected Disabled HeadsUpDisplay MaxSpeed Occupant Steer SteerFloat Throttle ThrottleFloat Torque TurnSpeed",
}
-- { class, the classes its properties are from }
local Classes = {
	{ "CornerWedgePart", "BasePart" },
	{ "FlagStand", "FlagStand Part FormFactorPart BasePart" },
	{ "IntersectOperation", "PartOperation TriangleMeshPart BasePart" },
	{ "MeshPart", "MeshPart TriangleMeshPart BasePart" },
	{ "NegateOperation", "PartOperation TriangleMeshPart BasePart" },
	{ "Part", "Part FormFactorPart BasePart" },
	{ "PartOperation", "PartOperation TriangleMeshPart BasePart" },
	{ "Seat", "Seat Part FormFactorPart BasePart" },
	{ "SkateboardPlatform", "SkateboardPlatform Part FormFactorPart BasePart" },
	{ "SpawnLocation", "SpawnLocation Part FormFactorPart BasePart" },
	{ "TrussPart", "TrussPart BasePart" },
	{ "UnionOperation", "PartOperation TriangleMeshPart BasePart" },
	{ "VehicleSeat", "VehicleSeat BasePart" },
	{ "WedgePart", "FormFactorPart BasePart" },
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
