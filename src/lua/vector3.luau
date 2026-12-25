--!nocheck
-- Vector3 as the native vector type (loaded by the prelude; lua/globals.rs).
--
-- In Roblox a Vector3 IS the native vector type (type() "vector", typeof() "Vector3"): the `vector`
-- library and Vector3 work on the same values, and libraries rely on it (Vide's spring keeps every
-- spring's state as vectors and returns a Vector3 spring's vector as its value; with a userdata
-- Vector3 its step raised on the first Vector3 spring, and Vide steps every spring of a VM in one
-- loop, so all of them stopped). Lune's Vector3 is a userdata, so scripts never see it: Vector3
-- values are native vectors (arithmetic, x / y / z, equality and tostring are the VM's), their
-- other members come from the vector type's metatable below. Lune's CFrame, Ray and Region3 take and
-- return vectors themselves (vendor patch: VectorArg, native_vector).
--
-- Measured in Studio 0.740 (the same script in both): Unit equals vector.normalize and Magnitude
-- vector.magnitude bit for bit, tostring prints each component as the VM prints a number
-- ("0.10000000149011612, 0.3333333432674408, 10000000000"), vectors are table keys by value,
-- getmetatable is locked.

local R, NativeTypeof = ...

local CreateVector = vector.create

-- Members the VM does not provide itself, over the `vector` library
local Magnitude = vector.magnitude
local Normalize = vector.normalize
local Dot = vector.dot
local Cross = vector.cross

local Charge, FuzzyEqCost, Atan2f = R.Charge, R.VectorFuzzyEqCost, R.Atan2f

-- A method's arguments as a playing client checks them (Studio 0.747, tools/parity/probes/datatype_errors.luau), from the
-- calling line: self named as a `.` call names it (only a `.` call can pass a wrong one), a later argument as a `:` call
-- reports it ("invalid argument #2 (Vector3 expected, got number)")
local function TypeName(Value)
	return if type(Value) == "vector" then "Vector3" else NativeTypeof(Value)
end

-- (the message for argument Index when it is no Vector3; the method raises it at level 2 for `.` and level 3 past
-- `__namecall` for `:`)
local function VectorProblem(Value, Index, Count, Method, Dotted)
	if type(Value) == "vector" then
		return nil
	end
	local To = if Index == 1 or Dotted then ` to '{Method}'` else ""
	if Index > Count then
		return `missing argument #{Index}{To} (Vector3 expected)`
	end
	return `invalid argument #{Index}{To} (Vector3 expected, got {TypeName(Value)})`
end

-- Whether a component Difference apart passes FuzzyEq's Limit for a self component of size Size (MakeFuzzyEq)
local function Near(Difference, Size, Limit)
	local Scale = Size + 1
	return Difference <= (if Scale == math.huge then Limit else Limit * Scale)
end

local function MakeFuzzyEq(Dotted)
	local Level = if Dotted then 3 else 4 -- (the line past the method's C function, lua/cfunction.rs, and a `:` call's __namecall)
	return function(...)
		local Count = select("#", ...)
		local Self, Other, Epsilon = ...
		local Problem = VectorProblem(Self, 1, Count, "FuzzyEq", Dotted) or VectorProblem(Other, 2, Count, "FuzzyEq", Dotted)
		if Problem then
			error(Problem, Level)
		end
		Charge(FuzzyEqCost)
		local Difference, Size = vector.abs(Self - Other), vector.abs(Self)
		local Limit = (if type(Epsilon) == "number" or type(Epsilon) == "string" then tonumber(Epsilon) else nil) or 1e-5
		-- (each component within eps times one more than the size of self's, as Vector2:FuzzyEq and CFrame:FuzzyEq's position:
		-- Studio 0.751, a play test's client and server, the studio_datatype_rules probe `fuzzy3`; eps alone once that is infinite)
		return Near(Difference.x, Size.x, Limit) and Near(Difference.y, Size.y, Limit) and Near(Difference.z, Size.z, Limit)
	end
end

local function MakeAngle(Dotted)
	local Level = if Dotted then 3 else 4 -- (as FuzzyEq's)
	return function(...)
		local Count = select("#", ...)
		local Self, Other, Axis = ...
		if Count < 2 then
			error(`Invalid number of arguments: {Count}, Vector3.Angle expect 2 or 3`, 0)
		end
		local Problem = VectorProblem(Self, 1, Count, "Angle", Dotted) or VectorProblem(Other, 2, Count, "Angle", Dotted)
			or (if Count >= 3 then VectorProblem(Axis, 3, Count, "Angle", Dotted) else nil)
		if Problem then
			error(Problem, Level)
		end
		local Normal = Cross(Self, Other)
		local Angle = Atan2f(Magnitude(Normal), Dot(Self, Other)) -- atan2f in floats, as a playing client (cframe_order probe)
		if Axis ~= nil and Dot(Normal, Axis) < 0 then
			return -Angle
		end
		return Angle
	end
end

-- Abs, Ceil, Floor, Sign, Dot, Cross, Max and Min are the `vector` library's functions behind C functions of their own
-- names that check the arguments first (lua/vector_methods.rs)
local Native, CopyFunction = R.VectorMethods, R.CopyFunction

local VectorMethods = {
	Dot = Native.Dot,
	Cross = Native.Cross,
	Abs = Native.Abs,
	Ceil = Native.Ceil,
	Floor = Native.Floor,
	Sign = Native.Sign,
	Max = Native.Max,
	Min = Native.Min,
	Lerp = Native.Lerp,
	lerp = Native.lerp,
	FuzzyEq = R.EngineFunction("FuzzyEq", true, true, MakeFuzzyEq(true)),
	Angle = R.EngineFunction("Angle", true, true, MakeAngle(true)),
}

local ColonExtras = {
	FuzzyEq = R.EngineFunction("FuzzyEq", true, true, MakeFuzzyEq(false)),
	Angle = R.EngineFunction("Angle", true, true, MakeAngle(false)),
}

-- The VM answers a vector's own members: x / y / z in either case (a key the compiler could not fold, `v[axis]`,
-- included) and Magnitude / Unit in either case (luaV_vectormember in patches/luau/05-vector-members.patch: the work clock charges them
-- Studio's 10-12 ns, where a function here cost a 15 ns host call). Methods are a table lookup, as in Studio
-- (a:Dot(b) 9-10 ns); the table's own metatable raises Studio's error for any other member, from the script's line.
R.SetVectorMetatable({
	-- (a method read as a value is a new function at every read, as a client's: Studio 0.747, method_values.luau. A Luau
	-- function, so the VM answers Magnitude and Unit before it is called; a C one it would call for them)
	__index = function(_, Key)
		local Method = VectorMethods[Key]
		if Method then return CopyFunction(Method) end
		-- (a key that is no string is the client's Luau check, from the calling line: `Vector3.one[1]` raises "invalid
		-- argument #2 (string expected, got number)" in Studio 0.747, tools/parity/probes/datatype_errors.luau)
		if type(Key) ~= "string" then error(`invalid argument #2 (string expected, got {TypeName(Key)})`, 2) end
		R.Charge(R.MemberMissedCost) error(`{Key} is not a valid member of Vector3`, 0)
	end,
	__namecall = R.MakeVectorNamecall(ColonExtras),
	-- an assignment raises Studio's "X cannot be assigned to" for any string or number key (a vector is a value), any other
	-- key the client's Luau check from the calling line (Studio 0.747, tools/parity/probes/datatype_errors.luau)
	__newindex = function(_, Key)
		if type(Key) ~= "string" and type(Key) ~= "number" then
			error(`invalid argument #2 (string expected, got {TypeName(Key)})`, 2)
		end
		error(`{Key} cannot be assigned to`, 0)
	end,
	__metatable = "The metatable is locked",
	-- The VM names a vector by this table's __type in its own errors, as a playing client does (Studio 0.748): "attempt to
	-- get length of a Vector3 value", "invalid argument #1 to 'floor' (number expected, got Vector3)"; type() still answers
	-- "vector", as there
	__type = "Vector3",
})

-- The script library's own members (the prelude's ScriptLibrary takes these before Lune's)
local Library = {
	zero = vector.zero,
	one = vector.one,
	xAxis = CreateVector(1, 0, 0),
	yAxis = CreateVector(0, 1, 0),
	zAxis = CreateVector(0, 0, 1),
	min = vector.min,
	max = vector.max,
}

-- Vector3.FromNormalId and FromAxis (and their lowercase names) take the item as a playing client's reflection casts it
-- (Studio 0.747, tools/parity/probes/datatype_errors.luau): an item of the enum, its value as a number (1 is Top, Y,
-- truncated: 1.5 too) or its name;
-- none or nil is "Argument 1 missing or nil", anything else "Unable to cast string to NormalId", without a position
local EnumItemName, EnumItemType, GetEnumItem = R.EnumItemName, R.EnumItemType, R.GetEnumItem

local function CastName(Value)
	local Kind = type(Value)
	if Kind == "number" then
		return "double"
	elseif Kind == "boolean" then
		return "bool"
	elseif Kind == "table" then
		return if next(Value) == nil or #Value > 0 then "Array" else "Dictionary"
	elseif Kind == "function" then
		return "Function"
	elseif Kind == "vector" then
		return "Vector3"
	end
	local Type = EnumItemType(Value) or NativeTypeof(Value)
	return if Type == "CFrame" then "CoordinateFrame" else Type
end

-- (the items' values, as Roblox's API dump lists them)
local NormalIdNames = { [0] = "Right", "Top", "Back", "Left", "Bottom", "Front" }
local AxisNames = { [0] = "X", "Y", "Z" }

local function EnumArgument(Value, EnumName, Names)
	if Value == nil then
		error("Argument 1 missing or nil", 0)
	end
	local Name = if EnumItemType(Value) == EnumName then EnumItemName(Value)
		elseif type(Value) == "number" then Names[if Value >= 0 then math.floor(Value) else math.ceil(Value)] -- (1.5 is 1)
		elseif type(Value) == "string" and GetEnumItem(EnumName, Value) ~= nil then Value
		else nil
	if Name == nil then
		error(`Unable to cast {CastName(Value)} to {EnumName}`, 0)
	end
	return Name
end

local Directions = {
	Right = CreateVector(1, 0, 0),
	Left = CreateVector(-1, 0, 0),
	Top = CreateVector(0, 1, 0),
	Bottom = CreateVector(0, -1, 0),
	Back = CreateVector(0, 0, 1),
	Front = CreateVector(0, 0, -1),
}
local Axes = { X = CreateVector(1, 0, 0), Y = CreateVector(0, 1, 0), Z = CreateVector(0, 0, 1) }

function Library.FromNormalId(Item)
	return Directions[EnumArgument(Item, "NormalId", NormalIdNames)]
end

function Library.FromAxis(Item)
	return Axes[EnumArgument(Item, "Axis", AxisNames)]
end

Library.fromNormalId = Library.FromNormalId
Library.fromAxis = Library.FromAxis

return Library
