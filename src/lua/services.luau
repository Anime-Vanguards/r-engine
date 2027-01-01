--!nocheck
-- The service methods that build script tables, may yield, or raise their errors at script level, which is why they are Luau. Hot
-- behaviours (DataModel, RunService, TweenService, ...) are Rust.
--
-- Runs with the shared script globals; R holds engine primitives (see lua/stubs.rs).

local R = ...
local Method = R.Method
local Getter = R.Getter
local ContentSetter = R.ContentSetter
local Create = R.Create
local RawSet = R.RawSet
local RawGet = R.RawGet
local Children = R.Children
local Missing = R.Missing
-- A method's string parameter as a client reads it (lua/convert.rs string_param, measured in a playing client and a server, Studio
-- 0.747: tools/parity/probes/string_parameter_methods.luau): a string as it is; nil raises "Argument n missing or nil"; a number
-- becomes its `%.20g` text, and any other value, after the engine warns `argument #n expects a string, but <type> was passed`
-- with the script's stack, the text the engine writes for it ("{}", "Instance", an EnumItem's name, ...)
local CastStringParam = R.StringParam
local WarnStringParam = R.WarnStringParam
local StringParam = {}
function StringParam.Read(Value, Argument)
	if type(Value) == "string" then
		return Value
	elseif Value == nil then
		error(`Argument {Argument} missing or nil`, 0)
	end
	return CastStringParam(Value, Argument)
end
R.StringArgument = StringParam.Read -- (server.luau)
local Options = R.Options
local Cost = R.Cost
local Mute = R.Mute
local Charge = R.Charge
local Pack, Unpack = table.pack, table.unpack; --[[ a CFrame parameter as a client casts it (PivotTo: measured, Studio 0.747, tools/parity/probes/instance_api_texts.luau): nil "Argument 1 missing or nil", another value "Unable to cast double to CoordinateFrame", without a position ]] local function CastCFrame(Value) if Value == nil then error("Argument 1 missing or nil", 0) end error(`Unable to cast {R.CastName(Value)} to CoordinateFrame`, 0) end

-- Methods Studio does in one native call that this file does in Luau price themselves (cost.rs: the whole call, measured
-- in Studio); the Instance API's charges for the reads and writes made here meanwhile are dropped.
local function Priced(Body)
	return function(...)
		Mute(true)
		local Results = Pack(pcall(Body, ...))
		Mute(false)
		if not Results[1] then
			error(Results[2], 0)
		end
		return Unpack(Results, 2, Results.n)
	end
end

local Extras = setmetatable({}, { __mode = "k" }) -- (what may hold an instance: it goes with the userdata, R.Kept with the instance)
local function Extra(Instance_)
	local Found = Extras[Instance_]
	if not Found then
		Found = {}
		Extras[Instance_] = Found
	end
	return Found
end

-- Luau's own argument error for a stub method, `Problem` ("missing argument #2") and `Detail`, at the script line that called it. A
-- stub runs under its method's C function (lua/instance.rs lua_method), which `x:Method()` reaches through the Instance __namecall
-- (lua/raw.rs; it has no name, as a client's), one level further up than `x.Method(x)`, and whose error leaves the method's name
-- out. The levels are counted from the frames themselves: the engine compiler may inline this function into the stub.
local Here = debug.info(1, "s")
local function ArgumentError(Method, Problem, Detail)
	local Level = 1
	while debug.info(Level, "s") == Here do
		Level += 1
	end
	local Source, Name = debug.info(Level + 1, "sn")
	local Colon = Source == "[C]" and Name == ""
	error(`{Problem}{if Colon then "" else ` to '{Method}'`} ({Detail})`, Level + (if Colon then 2 else 1))
end

local function EmptyPages()
	return {
		IsFinished = true,
		GetCurrentPage = function()
			return {}
		end,
		AdvanceToNextPageAsync = function() end,
	}
end

local EnumItem = R.GetEnumItem
local LocalPlayer = R.LocalPlayer

-- Players

Method("Players", "GetUserThumbnailAsync", function(_, UserId, ThumbnailType, ThumbnailSize)
	local TypeName = if ThumbnailType then ThumbnailType.Name else "HeadShot"
	local SizeName = if ThumbnailSize then ThumbnailSize.Name else "Size420x420"
	local Width, Height = string.match(SizeName, "(%d+)x(%d+)")
	local Kind = if TypeName == "AvatarBust" then "AvatarBust" elseif TypeName == "AvatarThumbnail" then "Avatar" else "AvatarHeadShot"
	return `rbxthumb://type={Kind}&id={string.format("%.0f", R.UserArgument(UserId, 1))}&w={Width or 420}&h={Height or 420}`, true, false -- (the third: a Studio 0.751 play test's, recording parity-loopback/studio_net_thumbnails)
end)

-- Measured in Studio (edit mode) for the user ids the project's stories use: the accounts' names,
-- and for ids without an account the error below; other ids fall back to User<id> offline.
local KnownUserNames = {
	[1] = "Roblox", [2] = "John Doe", [3] = "Jane Doe", [6] = "qa", [8] = "Toolbox", [33] = "morgan",
	[50] = "elvisarea51", [77] = "EZWrighter", [88] = "raabs", [99] = "OneRaven", [101] = "mraab",
	[102] = "sean", [103] = "opi511", [104] = "Thomas H", [105] = "Zap", [156] = "builderman",
	[200] = "pjjexpert", [261] = "Shedletsky",
}
local UnknownUserIds = { [4] = true, [5] = true, [7] = true, [9] = true, [10] = true, [11] = true, [12] = true }
Method("Players", "GetNameFromUserIdAsync", function(_, User)
	local Player, UserId = LocalPlayer(), R.UserArgument(User, 1)
	if Player and RawGet(Player, "UserId") == UserId then
		return RawGet(Player, "Name")
	end
	if KnownUserNames[UserId] then
		return KnownUserNames[UserId]
	end
	if UnknownUserIds[UserId] then
		error("Players:GetUserIdFromNameAsync() failed: Unknown user", 0)
	end
	Missing("Players", "GetNameFromUserIdAsync") return `User{UserId}` -- (an account's name is the web's: a stand-in)
end)
local function HumanoidDescription(Name) -- (an avatar is the web's: a default description stands in, and says so)
	return function() Missing("Players", Name) return Create("HumanoidDescription") end
end
Method("Players", "GetHumanoidDescriptionFromUserId", function() return R.NoWeb("Players:GetHumanoidDescriptionFromUserId() failed because HTTP unknown error (HttpError: ConnectFail)", 2) end) -- (R.NoWeb, below)
Method("Players", "GetHumanoidDescriptionFromUserIdAsync", function() return R.NoWeb("Players:GetHumanoidDescriptionFromUserId() failed because HTTP unknown error (HttpError: ConnectFail)", 2) end)
Method("Players", "GetHumanoidDescriptionFromOutfitId", HumanoidDescription("GetHumanoidDescriptionFromOutfitId"))
Method("Players", "GetHumanoidDescriptionFromOutfitIdAsync", HumanoidDescription("GetHumanoidDescriptionFromOutfitIdAsync"))
Method("Players", "GetFriendsAsync", function()
	return EmptyPages()
end)
-- A user id's rig: a bare Model holding a Humanoid, a stand-in that reports itself; a description's, as a client and a server build it (rigs.luau)
local function HumanoidModel(Name)
	Missing("Players", Name) local Model = Create("Model")
	local Humanoid = Create("Humanoid")
	R.SetParent(Humanoid, Model)
	return Model
end
for _, Name in { "CreateHumanoidModelFromDescription", "CreateHumanoidModelFromDescriptionAsync", "CreateHumanoidModelFromUserId", "CreateHumanoidModelFromUserIdAsync" } do
	Method("Players", Name, if string.find(Name, "UserId", 1, true) then function() return HumanoidModel(Name) end else function(_, Description, RigType) return R.Rigs().FromDescription(Description, RigType == Enum.HumanoidRigType.R6 or RigType == "R6" or RigType == 0) end) -- (its arguments checked as a client's: lua/arguments.rs CHECKED_STAND_INS)
end

-- UserService / TextChatService (offline: other users exist and may chat)
local UserInfoIds = { [1] = true, [2] = true, [3] = true, [8] = true, [33] = true, [50] = true, [77] = true, [156] = true, [200] = true, [261] = true }
local VerifiedUserIds = { [1] = true, [156] = true, [261] = true }
local function UserInfo(UserId)
	local Player = LocalPlayer()
	if Player and RawGet(Player, "UserId") == UserId then
		return { Id = UserId, Username = RawGet(Player, "Name"), DisplayName = RawGet(Player, "DisplayName"), HasVerifiedBadge = false }
	end
	if UserInfoIds[UserId] then
		return { Id = UserId, Username = KnownUserNames[UserId], DisplayName = KnownUserNames[UserId], HasVerifiedBadge = VerifiedUserIds[UserId] == true }
	end
	if KnownUserNames[UserId] or UnknownUserIds[UserId] or (type(UserId) == "number" and UserId < 0) then -- (none for "negative numbers": UserService's docs)
		return nil
	end
	Missing("UserService", "GetUserInfosByUserIdsAsync") return { Id = UserId, Username = `User{UserId}`, DisplayName = `User{UserId}`, HasVerifiedBadge = false } -- (an account's name is the web's: a stand-in)
end
Method("UserService", "GetUserInfosByUserIdsAsync", function(_, UserIds)
	local Result = {}
	for _, UserId in UserIds or {} do
		local Info = UserInfo(UserId)
		if Info then
			table.insert(Result, Info)
		end
	end
	return Result
end)
Method("TextChatService", "CanUserChatAsync", function()
	return true
end)
Method("TextChatService", "CanUsersChatAsync", function()
	return true
end)
Method("TextChatService", "CanUsersDirectChatAsync", function(_, _RequesterUserId, UserIds)
	return table.clone(UserIds or {})
end)

-- 3D geometry used by viewport framing and model presentation.

local function PartBounds(Root, Basis)
	Basis = Basis or CFrame.new()
	local Min, Max = nil, nil
	local function Visit(Node)
		if Node:IsA("BasePart") then
			local Transform = Basis:Inverse() * RawGet(Node, "CFrame")
			local Half = RawGet(Node, "Size") / 2
			for X = -1, 1, 2 do
				for Y = -1, 1, 2 do
					for Z = -1, 1, 2 do
						local Point = Transform * Vector3.new(Half.X * X, Half.Y * Y, Half.Z * Z)
						Min = if Min then Min:Min(Point) else Point
						Max = if Max then Max:Max(Point) else Point
					end
				end
			end
		end
		for _, Child in Children(Node) do
			Visit(Child)
		end
	end
	Visit(Root)
	if not Min then
		return nil, Vector3.zero
	end
	return Basis * CFrame.new((Min + Max) / 2), Max - Min
end

local function GetPivotInner(Self)
	if Self:IsA("BasePart") then
		return RawGet(Self, "CFrame") * RawGet(Self, "PivotOffset")
	elseif Self:IsA("Camera") then return RawGet(Self, "CFrame") end -- (measured: custom_event_receivers.luau)
	-- Measured (Studio 2026-10-16): a model's PrimaryPart, else its stored WorldPivotData (files,
	-- clones, PivotTo and WorldPivot writes set it), else the centre of its parts while it is unset.
	local Primary = RawGet(Self, "PrimaryPart")
	if Primary then
		return GetPivotInner(Primary)
	end
	local Stored = RawGet(Self, "WorldPivotData", true)
	if Stored then
		return Stored
	end
	local Center = PartBounds(Self, R.PivotBasis(Self)) -- (the bounding box about the part covering the most ground: R.PivotBasis, at the end)
	return Center or CFrame.new()
end
local function GetBoundingBoxInner(Self)
	local Pivot = GetPivotInner(Self)
	local Center, Size = PartBounds(Self, Pivot) -- (about the pivot itself, its position too: measured to the bit, 0.747)
	return Center or Pivot, Size
end

Method("PVInstance", "GetPivot", Priced(function(Self)
	Charge(Cost.ModelQuery) R.Placed(Self) -- (a part's pivot, a model's PrimaryPart's, is a placed read: world/gravity.rs placed_read)
	return GetPivotInner(Self)
end))
-- A model's stored pivot: its WorldPivotData. (A PVInstance is a part, a model or a Camera, whose pivot is its CFrame;
-- neither of the other two keeps one of its own.)
local function StorePivot(Self, Pivot)
	R.StorePivot(Self, Pivot) -- (it says WorldPivot, the pivot it has too: world/joints.rs store_pivot)
end
local function StoredPivot(Self) -- (Model.WorldPivot, whatever its PrimaryPart: its own, else its parts' centre: R.PivotBasis)
	return RawGet(Self, "WorldPivotData", true) or PartBounds(Self, R.PivotBasis(Self)) or CFrame.new()
end
-- Moves many parts as one step: the assemblies they belong to move and settle once it is done, instead of with each write.
-- How many of the parts moved with the assembly of another it moved.
-- (Kind: "model", "part", "each", "to" or "roots", how the writes move them and what they say; world/joints.rs Moves)
local function Together(Kind, Body)
	R.BeginMoves(Kind)
	local Ok, Error = pcall(Body)
	local Carried = R.EndMoves()
	if not Ok then
		error(Error, 0)
	end
	return Carried
end
-- What a PivotTo's moved parts cost (cost::PIVOT_PART, PIVOT_CARRIED, PIVOT_LOOSE, and PIVOT_AGAIN_MOVED for a frame's first move of
-- them): Moved of them, Carried of which followed their assembly.
local function PivotMoved(Self, Moved, Carried)
	Carried = math.min(Carried, Moved)
	if not Self:IsDescendantOf(workspace) then
		return Moved * Cost.PivotLoose
	end
	return (Moved - Carried) * Cost.PivotPart + Carried * Cost.PivotCarried + R.PivotAgain(Moved - Carried, Carried)
end
-- Every part under Self but Other goes where Placed puts it, and every nested model's pivot with it (PivotOf: which one), which is its own
-- from then on (one never set too: weld_model_moves_after.luau). The parts it moved, how many other descendants it
-- looked at, and the parts it left where they were.
local function MoveDescendants(Self, Placed, PivotOf, Read, Other)
	local Parts, Kept, Models, Descendants = 0, 0, 0, Self:GetDescendants()
	for _, Descendant in Descendants do
		if Descendant:IsA("BasePart") and Descendant ~= Other then
			local Current = if Read then Descendant.CFrame else RawGet(Descendant, "CFrame")
			local To = Placed(Current, Descendant)
			if To == Current then
				Kept += 1
			else
				Parts += 1
			end
			Descendant.CFrame = To
		elseif Descendant:IsA("Model") then
			Models += 1
			-- PivotTo and ScaleTo take its PrimaryPart's pivot, SetPrimaryPartCFrame its WorldPivot (weld_model_moves_nested.luau).
			StorePivot(Descendant, Placed(PivotOf(Descendant), Descendant))
		end
	end
	return Parts, #Descendants - Parts - Kept, Kept, Models
end
-- Measured (Studio 0.746, 2026-11-07): after PivotTo the pivot is the target exactly, every call. Composing
-- Delta = Target * Pivot:Inverse() onto the old one instead let its float error compound: the inverse is the transpose, so a
-- pivot scaled by s came back scaled by s squared, and a model pivoted every frame (an attack effect's spin) lost its
-- rotation in about 25 frames (its start part went to [0 0 0; 0 1 0; 0 0 0], the parts it emitted to NaN).
Method("PVInstance", "PivotTo", Priced(function(Self, Target) if typeof(Target) ~= "CFrame" then CastCFrame(Target) end
	if Self:IsA("BasePart") then
		-- Measured (Studio 2026-10-16): a part's PivotTo carries every part under it, through Folders, Attachments and
		-- Models, as one rigid move (an effect that moves its FX parts so: r-engine left a nested Slash 1,915 studs behind)
		-- (its CFrame is read here, as a write of it reads it, and a model's PivotTo does not: world/joints/unread.rs)
		local From, To = Self.CFrame, Target * RawGet(Self, "PivotOffset"):Inverse()
		local Below, Kept, Delta = 0, 0, To * From:Inverse() -- (from its CFrame to its new one, not from pivot to pivot: to the bit, weld_model_moves_last.luau)
		local Carried = Together(if Self:FindFirstChildWhichIsA("PVInstance", true) then "model" else "part", function() -- (a model, an empty one too, counts)
			Self.CFrame = To
			local _
			Below, _, Kept = MoveDescendants(Self, function(At) return Delta * At end, GetPivotInner, true)
		end)
		-- (put where it is, a part costs what one of a model's does: cost::PIVOT_KEPT)
		Charge((if To == From then Cost.PivotKept else Cost.PivotSingle) + Kept * Cost.PivotKept + PivotMoved(Self, Below, Carried))
	elseif Self:IsA("Camera") then
		Self.CFrame = Target -- (measured, custom_event_receivers.luau: its Focus and a part below it stay where they are)
		Charge(Cost.PivotSingle)
	else
		local Pivot = GetPivotInner(Self) R.ReadPivot(Self)
		local First = R.PivotBegin(Self, Pivot) and Self.Parent == nil
		local Moved, Others, Kept, Models = 0, 0, 0, 0
		local Carried = Together("model", function()
			Moved, Others, Kept, Models = MoveDescendants(Self, function(At, Item) return R.PivotPlace(Self, Item, Target, Pivot, At) end, GetPivotInner)
		end)
		local Offsets = if First then (Moved + Kept) * Cost.PivotOffsetPart + Models * Cost.PivotOffsetModel else 0
		Charge(Cost.PivotBase + PivotMoved(Self, Moved, Carried) + Kept * Cost.PivotKept + Others * Cost.PivotDescendant + Offsets)
		R.PivotDone(Self, Target)
		-- Parts and nested models report before WorldPivot, even on an unchanged target (weld_model_moves_after.luau).
		StorePivot(Self, Target) R.ReadPivot(Self) -- (its PrimaryPart alone by now: world/model_bounds.rs read_pivot)
	end
end))
Method("Model", "GetBoundingBox", Priced(function(Self)
	Charge(Cost.ModelQuery)
	return GetBoundingBoxInner(Self)
end))
Method("Model", "GetExtentsSize", Priced(function(Self)
	Charge(Cost.ModelExtentsQuery)
	local _, Size = GetBoundingBoxInner(Self)
	return Size
end))
-- The scale is a property, as in Roblox: files store it (serialized as ScaleFactor, read by rbx-dom as
-- Scale) and clones keep it, so a model saved at 0.01 reports 0.01 and ScaleTo(1) grows it 100x.
Method("Model", "GetScale", function(Self)
	Charge(Cost.ModelQuery)
	local Scale = RawGet(Self, "Scale")
	return if type(Scale) == "number" and Scale > 0 then vector.create(Scale, 0, 0).x else 1 -- (a float)
end)
-- ScaleTo scales every property with a geometric meaning (Model:ScaleTo's documentation: joint lengths,
-- particle sizes, sound roll-off; the Model Scale API announcement: "sizes, forces, speeds", Textures and
-- SurfaceGuis stretching like a Decal). Measured in Studio 2026-10-17 (ScaleTo 0.1, 1.6 and 0.5): every
-- property scaled below scales, and a Light's Range and a ParticleEmitter's or Beam's ZOffset keep theirs.
-- A Beam's or Trail's TextureLength is a
-- repeat count in Stretch mode and keeps it (devforum "ScaleTo incorrectly scales Trail.TextureLength",
-- April 2025: Roblox then scaled it in every mode, and the engineer who wrote ScaleTo answered that Stretch
-- should not scale and Wrap / Static should; Trail.WidthScale is a scale and keeps it too).
local function ScaledSequence(Sequence, Ratio)
	local Points = {}
	for _, Point in Sequence.Keypoints do
		table.insert(Points, NumberSequenceKeypoint.new(Point.Time, Point.Value * Ratio, Point.Envelope * Ratio))
	end
	return NumberSequence.new(Points)
end
local function ScaledUDim2(Size, Ratio)
	return UDim2.new(Size.X.Scale * Ratio, Size.X.Offset, Size.Y.Scale * Ratio, Size.Y.Offset)
end
local function ScaleEffect(Model, Descendant, Ratio, Old, Scale) R.ScaleMembers(Model, Descendant, Old, Scale)
	if Descendant:IsA("ParticleEmitter") then
		Descendant.Size = ScaledSequence(Descendant.Size, Ratio)
		Descendant.Speed = NumberRange.new(Descendant.Speed.Min * Ratio, Descendant.Speed.Max * Ratio)
		Descendant.Acceleration = Descendant.Acceleration / Old * Scale
	elseif Descendant:IsA("Beam") then
		Descendant.Width0 *= Ratio
		Descendant.Width1 *= Ratio
		Descendant.CurveSize0 *= Ratio
		Descendant.CurveSize1 *= Ratio
		if Descendant.TextureMode ~= Enum.TextureMode.Stretch then
			Descendant.TextureLength *= Ratio
		end
	elseif Descendant:IsA("Trail") then
		Descendant.MinLength *= Ratio
		Descendant.MaxLength *= Ratio
		if Descendant.TextureMode ~= Enum.TextureMode.Stretch then
			Descendant.TextureLength *= Ratio
		end
	elseif Descendant:IsA("Texture") then
		Descendant.StudsPerTileU *= Ratio
		Descendant.StudsPerTileV *= Ratio
		Descendant.OffsetStudsU *= Ratio
		Descendant.OffsetStudsV *= Ratio
	elseif Descendant:IsA("BillboardGui") then
		-- (a size's Scale is studs; its Offset pixels)
		Descendant.Size = ScaledUDim2(Descendant.Size, Ratio)
		Descendant.StudsOffset = Descendant.StudsOffset / Old * Scale
		Descendant.StudsOffsetWorldSpace = Descendant.StudsOffsetWorldSpace / Old * Scale
	end
end
-- A model sizes each part it scales from the part's size at scale 1, while the part keeps the size the model last gave it and stays in the model (and so with where a part, an attachment or a joint stands: all come back from 1.7 to the last bit, studio_scale_to_kept "place"; measured in a playing client, Roblox 0.747: 4x1x10 at ScaleTo(1e-4) reads 0.001 each way, past Size's 0.001-2048 hold, and is 4x1x10 again at 1; 30 steps from 1e-4 to 1 end at 8x1x30 exactly);
-- another Size, a clone, a nested model's own ScaleTo or leaving the model, also to come back, starts again from Size times the scale's inverse, a float (a clone of 3.4 studs at 1.7 is 1.9999999 at 1, "clone"; R.AtScaleOne: lua/stubs/scale_to.rs)
local SCALED_PLACE, SCALED_OFFSET = 1001, 1002 -- (slots past the places in ScalePowers)
Method("Model", "ScaleTo", Priced(function(Self, Scale)
	if Scale ~= Scale then return end if type(Scale) == "number" then Scale = vector.create(Scale, 0, 0).x end if type(Scale) ~= "number" or Scale <= 0 then error("Only positive non-zero scale values are allowed.", 0) elseif Scale == math.huge then return end -- (the scale is a float: one too small for it raises as 0 does, one too large changes nothing; Studio 0.751: studio_scale_to_members, and zero, negative and NaN: studio_model_mesh_decal_edges)
	local Old = Self:GetScale(); local Ratio = Scale / Old
	local Pivot = Self:GetPivot()
	local Looked, Parts, Attachments, Joints = 0, 0, 0, 0
	local Inverse = vector.create(1 / Old, 0, 0).x
	local function Scaled(Transform, Thing, Slot)
		if Old == Scale then return Transform end
		local Position = Transform.Position
		local X, Y, Z = nil, nil, nil
		if Thing then X, Y, Z = R.AtScaleOne(Self, Thing, Slot, Position) end
		local First = if X then vector.create(X, Y, Z) else Position * Inverse
		if Thing then R.KeepAtScaleOne(Self, Thing, Slot, First * Scale, First.X, First.Y, First.Z) end
		return Transform.Rotation + First * Scale
	end
	-- (a part's place from the pivot, kept while it stands where the model put it from this pivot; at the scale it has already it is written where it is)
	local Firsts = {}
	local function Placed(Part)
		local At = RawGet(Part, "CFrame")
		if Old == Scale then return At end
		local From = Pivot:ToObjectSpace(At)
		local X, Y, Z = R.AtScaleOne(Self, Part, SCALED_PLACE, At.Position)
		local First = if X and Pivot * (vector.create(X, Y, Z) * Old) == At.Position then vector.create(X, Y, Z) else From.Position * Inverse
		Firsts[Part] = First
		return Pivot * (From.Rotation + First * Scale)
	end
	-- (a joint one of whose parts is outside the model keeps its offsets; a part it doesn't have is no part outside, and what the model gave it before
	-- still counts once both are in: Roblox 0.751, a client and a server alike: weld_scaled_joints.luau)
	local function Scales(Joint)
		for _, Name in { "Part0", "Part1" } do
			local Part = RawGet(Joint, Name)
			if Part and not Part:IsDescendantOf(Self) then return false end
		end
		return true
	end
	local Descendants = Self:GetDescendants() for _, Inner in Descendants do if Inner:IsA("Model") then StorePivot(Inner, Pivot * Scaled(Pivot:ToObjectSpace(GetPivotInner(Inner)))) end end
	Together("roots", function() R.ScaleMembers(Self, Self, Old, Scale) -- (a Tool's Grip, a ProceduralModel's Size; the models in it say their pivots first, at a scale it has already too: weld_model_moves_after.luau)
		for _, Joint in Descendants do if Joint:IsA("JointInstance") and Scales(Joint) then Joint.C0 = Scaled(Joint.C0, Joint, SCALED_PLACE) Joint.C1 = Scaled(Joint.C1, Joint, SCALED_OFFSET) end end
		for _, Part in Descendants do if Part:IsA("BasePart") then Part.CFrame = Placed(Part) end end R.MoveRoots() -- (the joints say theirs, then the parts, before any says its Size: weld_model_moves.luau)
		for _, Descendant in Descendants do
			Looked += 1
			ScaleEffect(Self, Descendant, Ratio, Old, Scale)
			if Descendant:IsA("BasePart") then
				Parts += 1
				local Size = Descendant.Size
				local X, Y, Z = R.AtScaleOne(Self, Descendant, 0, Size)
				local First = if X then vector.create(X, Y, Z) elseif Old == Scale then nil else Size * Inverse
				if First then
					Descendant.Size = First * Scale
					R.KeepAtScaleOne(Self, Descendant, 0, Descendant.Size, First.X, First.Y, First.Z)
				end
				Descendant.PivotOffset = Scaled(Descendant.PivotOffset, Descendant, SCALED_OFFSET)
			elseif Descendant:IsA("Model") then
				-- (measured 2026-10-16: a nested model's stored pivot scales about the pivot like its parts; measured 2026-11-30 in a playing client, Roblox 0.747: its own scale goes with it, an inner model reading the outer ratio)
				RawSet(Descendant, "Scale", Descendant:GetScale() / Old * Scale, "unsignalled")
			elseif Descendant:IsA("Attachment") then
				Attachments += 1
				Descendant.CFrame = Scaled(Descendant.CFrame, Descendant, SCALED_PLACE)
			elseif Descendant:IsA("JointInstance") then
				Joints += 1
			elseif Descendant:IsA("WeldConstraint") then
				-- its parts' relative CFrame, once it took one (State bit 2; world/joints.rs). It says nothing of it
				-- (Roblox 0.751, a client and a server: weld_model_moves.luau)
				if bit32.band(RawGet(Descendant, "State") or 0, 2) ~= 0 and Scales(Descendant) then
					RawSet(Descendant, "CFrame0", Scaled(RawGet(Descendant, "CFrame0"), Descendant, SCALED_PLACE), "unsignalled")
				end
			elseif Descendant:IsA("DataModelMesh") then
				-- Only a file mesh's Scale is in studs: the other shapes scale with their part's Size, so
				-- ScaleTo keeps it (measured in Studio 2026-10-11: Head and Sphere stay 1.25, FileMesh 2.5)
				Descendant.Offset = Descendant.Offset / Old * Scale
				if Descendant.ClassName == "FileMesh" or Descendant:IsA("SpecialMesh") and Descendant.MeshType == Enum.MeshType.FileMesh then
					Descendant.Scale = Descendant.Scale / Old * Scale
				end
			end
		end
	end)
	RawSet(Self, "Scale", Scale, "unsignalled") if Ratio ~= 1 then R.ReadPlaces(Self) end
	for Part, First in Firsts do R.KeepAtScaleOne(Self, Part, SCALED_PLACE, RawGet(Part, "CFrame").Position, First.X, First.Y, First.Z) end -- (once its joints have placed it)
	-- (Studio looks at every descendant either way; a rescale costs more for the parts, attachments and joints it rewrites, a placed model's parts most)
	local Cost_ = Looked * Cost.ScaleScanned
	if Ratio ~= 1 then
		Cost_ += Parts * (if Self:IsDescendantOf(workspace) then Cost.ScalePartPlaced else Cost.ScalePartLoose) + Attachments * Cost.ScaleAttachment + Joints * Cost.ScaleJoint
	end
	Charge(Cost_)
end))
local PrimaryPartCFrame -- Model:GetPrimaryPartCFrame and SetPrimaryPartCFrame (defined at this file's end: it moves no line)
Method("Model", "GetPrimaryPartCFrame", function(Self)
	return PrimaryPartCFrame(Self)
end)
Method("Model", "SetPrimaryPartCFrame", function(Self, ...)
	PrimaryPartCFrame(Self, select("#", ...), ...) end)
Method("Model", "MoveTo", function(Self, Position)
	if Self:IsDescendantOf(game) then R.MoveModel(Self, Position) end -- (the pivot's position to Position, its rotation kept: R.MoveModel)
end)
Method("Model", "TranslateBy", function(Self, Offset)
	R.TranslateModel(Self, Offset) -- (each part's position by the offset; no pivot moves: R.TranslateModel)
end)

for _, Name in { "ApplyDescription", "ApplyDescriptionAsync", "ApplyDescriptionReset", "ApplyDescriptionResetAsync" } do -- (a description's scales and colours: rigs.luau ApplyDescription)
	Method("Humanoid", Name, function(Self, Description) R.Rigs().ApplyDescription(Self, Description, Name) end)
end
Method("Humanoid", "GetAccessories", function(Self)
	local Result = {}
	for _, Child in Children(Self.Parent or Self) do
		if Child:IsA("Accessory") then
			table.insert(Result, Child)
		end
	end
	return Result
end)
Method("Humanoid", "GetAppliedDescription", function(Self)
	return R.Rigs().AppliedDescription(Self) -- (rigs.luau; Humanoid:AddAccessory is at this file's end: it moves no line)
end)

-- Path2D: its control points, their errors and the curve queries are the engine's (path2d.rs), where a host's
-- layout reads the points.

-- What is kept of an EditableImage (its pixels) and of an instance that shows one (Shown, the images) lives as long as the
-- instance does (stubs.rs R.Kept), not as long as its userdata, which the collector takes once no script holds it. Nothing
-- in it may lead back to its instance, which would never be freed (a service never is): what a script gives another to hold is Extra's
local Images = setmetatable({}, { __mode = "k" })
local function ImageData(Instance_)
	local Found = Images[Instance_]
	if not Found then
		Found = R.Kept(Instance_, true)
		Images[Instance_] = Found
	end
	return Found
end

-- EditableImage: RGBA pixels (images/rs: an image loaded from an asset holds the asset's, decoded; a new
-- one starts transparent black). One never written keeps its asset's id, so a SurfaceAppearance built
-- from it draws the asset as Roblox shows it; once written, every SurfaceAppearance built from it is
-- pointed at a PNG snapshot of its pixels, one per resumption that wrote it, which the recorder plays
-- back as the map changing. The Draw methods draw nothing offline.
local SnapshotsDue = {}
local SnapshotScheduled = false

local function ImageSize(Image)
	local Size = RawGet(Image, "Size")
	return math.floor(Size.X), math.floor(Size.Y)
end

local function ImagePixels(Image)
	local Data = ImageData(Image)
	if not Data.Pixels then
		local Width, Height = ImageSize(Image)
		Data.Pixels = buffer.create(Width * Height * 4) R.PixelBytes(Image, Width * Height * 4)
	end
	return Data.Pixels
end

-- A snapshot of the image as it is now, as a map's content (nil when it could not be written): one
-- file until the image is written again, whatever shows it, and one for its data-model copies (Copied).
local function Snapshot(Image, Copied)
	local Data, Kept = ImageData(Image), if Copied then "CopySnapshot" else "Snapshot"
	if Data[Kept] then
		return Data[Kept]
	end
	local Width, Height = ImageSize(Image)
	local Path, Problem = R.SaveImage(Width, Height, ImagePixels(Image), Copied)
	if not Path then
		warn(`EditableImage: its pixels could not be kept for the render ({Problem})`)
		return nil
	end
	Data[Kept] = Content.fromUri(`file://{Path}`)
	return Data[Kept]
end

local function TakeSnapshots()
	SnapshotScheduled = false
	local Due = SnapshotsDue
	SnapshotsDue = {}
	for Image in Due do
		local Users = ImageData(Image).Users
		local Map = nil
		for Slot in Users or {} do
			local Surface, Shows = R.ShowingAt(Slot), false
			for Property, Shown in if Surface then ImageData(Surface).Shown else {} do
				if Shown == Image then
					-- (a SurfaceAppearance's map, else the string id a Content view writes; an engine write: scripts get no
					-- Changed event, as a client's image writes give none, but the recorder sees it change)
					Shows, Map = true, if Map == nil then Snapshot(Image) or false else Map
					if Map then RawSet(Surface, Property, if Surface:IsA("SurfaceAppearance") then Map else Map.Uri, "unsignalled") end
				end
			end
			if not Shows then Users[Slot] = nil end
		end
	end
end

local function Written(Image)
	local Data = ImageData(Image)
	Data.Source = nil
	Data.Snapshot = nil
	Data.CopySnapshot = nil
	if Data.Users and next(Data.Users) ~= nil then
		SnapshotsDue[Image] = true
		if not SnapshotScheduled then
			SnapshotScheduled = true
			task.defer(TakeSnapshots)
		end
	end
end

-- The rows of a Position/Size rectangle inside the image: (x, y, width, height), clipped.
local function Rectangle(Image, Position, Size)
	local Width, Height = ImageSize(Image)
	local X = math.clamp(math.floor(Position.X), 0, Width)
	local Y = math.clamp(math.floor(Position.Y), 0, Height)
	local W = math.clamp(math.floor(Size.X), 0, Width - X)
	local H = math.clamp(math.floor(Size.Y), 0, Height - Y)
	return X, Y, W, H, Width
end

-- (DrawTriangle is not a game script's to call: lua/capabilities.rs)

-- A colour channel and an opacity (1 - transparency) as the draw methods take them, in 0-1 (measured in a 0.747 client: `x * 256` cut toward zero and kept under 256, a negative one wrapping as a byte: a transparency of 1.5 draws at half); an argument a client requires
local function Channel(Value) local Scaled = Value * 256 Scaled = if Scaled < 0 then math.ceil(Scaled) else math.floor(Scaled) return (math.min(Scaled, 255) % 256) / 255 end
local function Opacity(Transparency) return Channel(1 - (Transparency or 0)) end
local function CombineOr(CombineType, Default) return if CombineType == nil then Enum.ImageCombineType[Default] else CombineType end

-- The columns X1 to X2 - 1 and rows Y1 to Y2 - 1 a W0 by H0 draw at X0, Y0 covers inside the image, and the image's width; nil when it covers none.
-- The draw combines each of those pixels as a client combines them (images.rs combine), in one call to Rust (R.DrawColour, R.DrawImage,
-- R.DrawImageTransformed): no Luau work and nothing allocated a pixel
local function Clip(Self, X0, Y0, W0, H0)
	local Width, Height = ImageSize(Self)
	local X1, Y1 = math.max(X0, 0), math.max(Y0, 0)
	local X2, Y2 = math.min(X0 + W0, Width), math.min(Y0 + H0, Height)
	if X2 <= X1 or Y2 <= Y1 then
		return nil
	end
	return X1, Y1, X2, Y2, Width
end
-- The combine type and alpha type a draw combines by, as images.rs Blend::named reads them: the combine type's name ("BlendSourceOver" when it is
-- no EnumItem), followed by "/LockCanvasAlpha" or "/LockCanvasColor" when the alpha type (an item, its name or its value) locks the image's
-- alpha or colour. Studio 0.751 draws with every ImageCombineType and ImageAlphaType (api_747.luau, client and server); how each of the seven
-- that 0.747 refused combines is the reference's description of it (images.rs combine_as).
local function ItemName(EnumType, Value)
	if typeof(Value) == "EnumItem" then return Value.Name elseif type(Value) == "string" then return Value end
	if type(Value) == "number" then local Item = EnumType:FromValue(Value) return Item and Item.Name end
	return nil
end
local function KindOf(CombineType, AlphaType)
	local Kind = if typeof(CombineType) == "EnumItem" then CombineType.Name else "BlendSourceOver"
	local Alpha = ItemName(Enum.ImageAlphaType, AlphaType)
	if Alpha == "LockCanvasAlpha" or Alpha == "LockCanvasColor" then
		return `{Kind}/{Alpha}`
	end
	return Kind
end

-- (the reference's defaults: transparency 0, combineType Overwrite for a shape and AlphaBlend for DrawImage; a Studio 0.751 recording draws without them too, editable_image_draw.luau)
Method("EditableImage", "DrawRectangle", function(Self, Position, Size, Color, Transparency, CombineType, AlphaBlendType)
	CombineType = CombineOr(CombineType, "Overwrite")
	-- ("Unlike other drawing methods, this cannot be outside the canvas bounds": the words of a Studio 0.751 play test, editable_image_draw.luau)
	if Position.X < 0 or Position.Y < 0 then
		error("EditableImage:DrawRectangle expects position.X and position.Y to be greater than or equal to 0", 0)
	end
	-- (nor run past it: Studio 0.751, a play test's client, studio_editable_image_edges.luau rect-past-edge)
	local Width, Height = ImageSize(Self)
	if Position.X + Size.X > Width or Position.Y + Size.Y > Height then
		error("EditableImage:DrawRectangle expects position + size to be within EditableImage bounds", 0)
	end
	local R_, G, B, A = Channel(Color.R), Channel(Color.G), Channel(Color.B), Opacity(Transparency)
	local X1, Y1, X2, Y2, Width = Clip(Self, math.floor(Position.X), math.floor(Position.Y), math.floor(Size.X), math.floor(Size.Y))
	if X1 then
		R.DrawColour(ImagePixels(Self), Width, KindOf(CombineType, AlphaBlendType), X1, Y1, X2, Y2, R_, G, B, A)
		Written(Self)
	end
end)

Method("EditableImage", "DrawImage", function(Self, Position, Image, CombineType, AlphaBlendType)
	CombineType = CombineOr(CombineType, "AlphaBlend")
	if typeof(Image) ~= "Object" or not Image:IsA("EditableImage") then error("EditableImage:DrawImage expects non nil srcImage", 0) end
	local Width, Height = ImageSize(Image)
	local Source = ImagePixels(Image)
	local X0, Y0 = math.floor(Position.X), math.floor(Position.Y)
	local X1, Y1, X2, Y2, Stride = Clip(Self, X0, Y0, Width, Height)
	if X1 then
		R.DrawImage(ImagePixels(Self), Stride, KindOf(CombineType, AlphaBlendType), X1, Y1, X2, Y2, Source, Width, Height, X0, Y0)
		Written(Self)
	end
end)
-- Whether a Draw call anti-aliases its edges: its AntiAliasing argument, Enabled by default (Roblox's EditableImage reference gives DrawCircle and DrawLine `antiAliasing: AntiAliasing = Enabled`).
local function Smooth(AntiAliasing) return not (typeof(AntiAliasing) == "EnumItem" and AntiAliasing.Name == "Disabled") end

-- One pixel of a shape (DrawCircle, DrawLine) covered by `Cover` (0-1): its colour combined at that share (images.rs combine: the alpha scaled, Overwrite mixed with the pixel)
local function Plot(Self, X, Y, Kind, Colour, Cover)
	local Width, Height = ImageSize(Self)
	if Cover > 0 and X >= 0 and Y >= 0 and X < Width and Y < Height then
		R.Combine(ImagePixels(Self), (Y * Width + X) * 4, Kind, Colour[1], Colour[2], Colour[3], Colour[4], true, Cover)
	end
end

-- DrawImageProjected(mesh, projection, brush) and SampleImageProjected(mesh, texture, projection, brush), as Roblox's EditableImage
-- reference describes them (docs_editable_image_projected.luau; the missing Direction's error is a 0.747 client's). The projector's box
-- is Size.X by Size.Y across and Size.Z deep about its Position (own: the page says "projector position" and "projection depth" and not
-- which end of the depth it is), facing Direction with Up up. Draw gives each texel of the mesh's UV map whose point is in the box on
-- a face toward the projector the Decal's pixel there; Sample gives each pixel of the image the texture's texel of the closest such
-- point. FadeAngle fades a face turned from the projector: whole up to that angle, none at 90 degrees; without one none does.
local function Projector(Config)
	if type(Config) ~= "table" or Config.Direction == nil then
		error("EditableImage::DrawImageProjected Param ProjectionParams, is missing Direction", 0)
	end
	local Size = Config.Size or Vector3.one
	local Forward = vector.normalize(Config.Direction)
	local Right = vector.cross(Forward, Config.Up or Vector3.yAxis)
	if vector.magnitude(Right) < 1e-5 then
		Right = vector.cross(Forward, Vector3.xAxis)
	end
	Right = vector.normalize(Right)
	local Upward = vector.cross(Right, Forward)
	local Origin = Config.Position or Vector3.zero
	return Forward, function(Point)
		local Away = Point - Origin
		return vector.dot(Away, Right) / Size.X + 0.5, 0.5 - vector.dot(Away, Upward) / Size.Y, vector.dot(Away, Forward) / Size.Z
	end
end
-- Calls Face(points, uvs, share) for each triangle of the mesh turned toward the projector
local function FacesToward(Mesh, Forward, FadeAngle, Face)
	for _, Id in Mesh:GetFaces() do
		local Vertices, Uvs = Mesh:GetFaceVertices(Id), Mesh:GetFaceUVs(Id)
		for Third = 3, #Vertices do
			local Points, Places = {}, {}
			for At, Corner in { 1, Third - 1, Third } do
				Points[At] = Mesh:GetPosition(Vertices[Corner])
				Places[At] = if Uvs[Corner] then Mesh:GetUV(Uvs[Corner]) or Vector2.zero else Vector2.zero
			end
			local Normal = vector.cross(Points[2] - Points[1], Points[3] - Points[1])
			local Facing = if vector.magnitude(Normal) > 0 then -vector.dot(vector.normalize(Normal), Forward) else 0
			if Facing > 1e-6 then
				local Angle = math.deg(math.acos(math.min(Facing, 1)))
				Face(Points, Places, if FadeAngle >= 90 then 1 else math.clamp((90 - Angle) / (90 - FadeAngle), 0, 1))
			end
		end
	end
end
-- Calls Pixel(x, y, w1, w2, w3) for each pixel of a Width by Height image whose centre is in the triangle, with its weights
local function Rasterize(Width, Height, X1, Y1, X2, Y2, X3, Y3, Pixel)
	local Area = (X2 - X1) * (Y3 - Y1) - (X3 - X1) * (Y2 - Y1)
	if Area == 0 or Area ~= Area then
		return
	end
	for Y = math.max(math.floor(math.min(Y1, Y2, Y3)), 0), math.min(math.ceil(math.max(Y1, Y2, Y3)), Height) - 1 do
		for X = math.max(math.floor(math.min(X1, X2, X3)), 0), math.min(math.ceil(math.max(X1, X2, X3)), Width) - 1 do
			local PX, PY = X + 0.5, Y + 0.5
			local W2 = ((PX - X1) * (Y3 - Y1) - (X3 - X1) * (PY - Y1)) / Area
			local W3 = ((X2 - X1) * (PY - Y1) - (PX - X1) * (Y2 - Y1)) / Area
			local W1 = 1 - W2 - W3
			if W1 >= -1e-9 and W2 >= -1e-9 and W3 >= -1e-9 then
				Pixel(X, Y, W1, W2, W3)
			end
		end
	end
end
local function PixelAt(Pixels, Width, Height, U, V)
	local At = (math.clamp(math.floor(V * Height), 0, Height - 1) * Width + math.clamp(math.floor(U * Width), 0, Width - 1)) * 4
	return buffer.readu8(Pixels, At) / 255, buffer.readu8(Pixels, At + 1) / 255, buffer.readu8(Pixels, At + 2) / 255, buffer.readu8(Pixels, At + 3) / 255
end
local function ProjectedMesh(Name, Mesh)
	if typeof(Mesh) == "Object" and Mesh:IsA("EditableMesh") then
		return Mesh
	end
	Missing("EditableImage", `{Name} (with a WrapTextureTransfer)`)
	return nil
end
Method("EditableImage", "DrawImageProjected", function(Self, Source, Projection, Brush)
	local Forward, Into = Projector(Projection)
	local Decal = if type(Brush) == "table" then Brush.Decal else nil
	if typeof(Decal) ~= "Object" or not Decal:IsA("EditableImage") then
		error("EditableImage:DrawImageProjected expects a Decal in its brush", 0)
	end
	local Mesh = ProjectedMesh("DrawImageProjected", Source)
	if not Mesh then
		return
	end
	local Width, Height = ImageSize(Self)
	local DecalWidth, DecalHeight = ImageSize(Decal)
	local Pixels, From = ImagePixels(Self), ImagePixels(Decal)
	local Kind, Intensity = KindOf(Brush.ColorBlendType, Brush.AlphaBlendType), math.clamp(Brush.BlendIntensity or 1, 0, 1)
	-- (a texel two faces share is drawn once)
	local Done = buffer.create(Width * Height)
	FacesToward(Mesh, Forward, Brush.FadeAngle or 90, function(Points, Places, Share)
		Rasterize(Width, Height, Places[1].X * Width, Places[1].Y * Height, Places[2].X * Width, Places[2].Y * Height, Places[3].X * Width, Places[3].Y * Height, function(X, Y, W1, W2, W3)
			local U, V, Deep = Into(Points[1] * W1 + Points[2] * W2 + Points[3] * W3)
			local At = Y * Width + X
			if U < 0 or U >= 1 or V < 0 or V >= 1 or math.abs(Deep) > 0.5 or buffer.readu8(Done, At) ~= 0 then
				return
			end
			buffer.writeu8(Done, At, 1)
			local Red, Green, Blue, Alpha = PixelAt(From, DecalWidth, DecalHeight, U, V)
			R.Combine(Pixels, At * 4, Kind, Red, Green, Blue, Alpha, true, Share * Intensity)
		end)
	end)
	Written(Self)
end)
Method("EditableImage", "SampleImageProjected", function(Self, Source, Texture, Projection, Brush)
	local Forward, Into = Projector(Projection)
	if typeof(Texture) ~= "Object" or not Texture:IsA("EditableImage") then
		error("EditableImage:SampleImageProjected expects a sourceTexture", 0)
	end
	Brush = if type(Brush) == "table" then Brush else {}
	local Mesh = ProjectedMesh("SampleImageProjected", Source)
	if not Mesh then
		return
	end
	local Width, Height = ImageSize(Self)
	local TextureWidth, TextureHeight = ImageSize(Texture)
	local Pixels, From = ImagePixels(Self), buffer.create(buffer.len(ImagePixels(Texture)))
	buffer.copy(From, 0, ImagePixels(Texture))
	local Kind = KindOf(Brush.ColorBlendType, Brush.AlphaBlendType)
	local Closest = {}
	FacesToward(Mesh, Forward, Brush.FadeAngle or 180, function(Points, Places, Share)
		local U1, V1, D1 = Into(Points[1])
		local U2, V2, D2 = Into(Points[2])
		local U3, V3, D3 = Into(Points[3])
		Rasterize(Width, Height, U1 * Width, V1 * Height, U2 * Width, V2 * Height, U3 * Width, V3 * Height, function(X, Y, W1, W2, W3)
			local Deep, At = D1 * W1 + D2 * W2 + D3 * W3, Y * Width + X
			local Known = Closest[At]
			if math.abs(Deep) <= 0.5 and (not Known or Deep < Known[1]) then
				local Place = Places[1] * W1 + Places[2] * W2 + Places[3] * W3
				Closest[At] = { Deep, Place.X, Place.Y, Share }
			end
		end)
	end)
	for At, Found in Closest do
		local Red, Green, Blue, Alpha = PixelAt(From, TextureWidth, TextureHeight, Found[2], Found[3])
		R.Combine(Pixels, At * 4, Kind, Red, Green, Blue, Alpha, true, Found[4])
	end
	Written(Self)
end)

-- DrawCircle (measured in a 0.747 client, 8 circles: the centre the pixel it lies in, the radius rounded, under 1 "EditableImage:DrawCircle expects radius must be > 0"; a pixel at distance d from the centre pixel covered smoothstep(radius - d) clamped to 0-1, all of it
-- inside when not smoothed, d^2 at most radius^2)
Method("EditableImage", "DrawCircle", function(Self, Center, Radius, Color, Transparency, CombineType, AntiAliasing, AlphaBlendType)
	CombineType = CombineOr(CombineType, "Overwrite")
	Radius = math.floor(Radius + 0.5)
	if Radius <= 0 then error("EditableImage:DrawCircle expects radius must be > 0", 0) end
	local Colour, Kind, Soft = { Channel(Color.R), Channel(Color.G), Channel(Color.B), Opacity(Transparency) }, KindOf(CombineType, AlphaBlendType), Smooth(AntiAliasing)
	local CX, CY = math.floor(Center.X), math.floor(Center.Y)
	for Y = CY - Radius, CY + Radius do
		for X = CX - Radius, CX + Radius do
			local D2 = (X - CX) ^ 2 + (Y - CY) ^ 2
			local T = math.clamp(Radius - math.sqrt(D2), 0, 1)
			Plot(Self, X, Y, Kind, Colour, if Soft then T * T * (3 - 2 * T) elseif D2 <= Radius * Radius then 1 else 0)
		end
	end
	Written(Self)
end)

-- (a Vector3's component is a float32)
local function F32(Value) return Vector3.new(Value, 0, 0).X end

-- DrawLine: from the pixel each end lies in (an end under 0 "EditableImage:DrawLine expects p1 to be greater than or equal to 0, 0"); smoothed, Xiaolin Wu's line (measured in a 0.747 client, 15 lines: each end's pixels at half, a pixel plotted twice combined twice); not smoothed, one pixel a step along its longer axis, the nearest
Method("EditableImage", "DrawLine", function(Self, P1, P2, Color, Transparency, CombineType, AntiAliasing, AlphaBlendType)
	CombineType = CombineOr(CombineType, "Overwrite")
	for Index, Point in { P1, P2 } do if Point.X < 0 or Point.Y < 0 then error(`EditableImage:DrawLine expects p{Index} to be greater than or equal to 0, 0`, 0) end end
	local Colour, Kind = { Channel(Color.R), Channel(Color.G), Channel(Color.B), Opacity(Transparency) }, KindOf(CombineType, AlphaBlendType)
	local X0, Y0, X1, Y1 = math.floor(P1.X), math.floor(P1.Y), math.floor(P2.X), math.floor(P2.Y)
	local Steep = math.abs(Y1 - Y0) > math.abs(X1 - X0)
	if Steep then X0, Y0, X1, Y1 = Y0, X0, Y1, X1 end
	if X0 > X1 then X0, X1, Y0, Y1 = X1, X0, Y1, Y0 end
	-- (in single precision, as a client steps it)
	local Gradient = if X1 == X0 then 1 else F32((Y1 - Y0) / (X1 - X0))
	local function Put(X, Y, Cover) if Steep then Plot(Self, Y, X, Kind, Colour, Cover) else Plot(Self, X, Y, Kind, Colour, Cover) end end
	if not Smooth(AntiAliasing) then
		for X = X0, X1 do Put(X, math.floor(Y0 + Gradient * (X - X0) + 0.5), 1) end
		Written(Self)
		return
	end
	-- (ends on whole pixels: each end's pixel at half, the one beside it at nothing)
	Put(X0, Y0, 0.5)
	Put(X1, Y1, 0.5)
	local Y = F32(Y0 + Gradient)
	for X = X0 + 1, X1 - 1 do
		local Row = math.floor(Y)
		Put(X, Row, F32(1 - F32(Y - Row)))
		Put(X, Row + 1, F32(Y - Row))
		Y = F32(Y + Gradient)
	end
	Written(Self)
end)

-- DrawImageTransformed(position, scale, rotation, image, options): the image scaled, turned by `rotation` degrees about its PivotPoint (default its centre) and placed with that pivot at `position`, sampled
-- bilinearly (SamplingMode Pixelated: the nearest pixel), combined by options.CombineType (default AlphaBlend), as Roblox's EditableImage reference describes it (the Studio 0.751 recording of editable_image_draw.luau byte for byte; no image "EditableImage:DrawImageTransformed expects non-nil srcImage")
Method("EditableImage", "DrawImageTransformed", function(Self, Position, Scale, Rotation, Image, Options)
	Options = Options or {}
	if typeof(Image) ~= "Object" or not Image:IsA("EditableImage") then error("EditableImage:DrawImageTransformed expects non-nil srcImage", 0) end
	local Width, Height = ImageSize(Image)
	local Source = ImagePixels(Image)
	local Pivot = Options.PivotPoint or Vector2.new(Width / 2, Height / 2)
	local SX, SY = Scale.X, Scale.Y
	if SX == 0 or SY == 0 then
		return
	end
	local Angle = math.rad(Rotation or 0)
	local C, S = math.cos(Angle), math.sin(Angle)
	local Nearest = typeof(Options.SamplingMode) == "EnumItem" and Options.SamplingMode.Name == "Pixelated"
	-- the destination box of the transformed image's corners
	local MinX, MinY, MaxX, MaxY = math.huge, math.huge, -math.huge, -math.huge
	for _, Corner in { { 0, 0 }, { Width, 0 }, { 0, Height }, { Width, Height } } do
		local LX, LY = (Corner[1] - Pivot.X) * SX, (Corner[2] - Pivot.Y) * SY
		local X, Y = Position.X + LX * C - LY * S, Position.Y + LX * S + LY * C
		MinX, MinY, MaxX, MaxY = math.min(MinX, X), math.min(MinY, Y), math.max(MaxX, X), math.max(MaxY, Y)
	end
	local X0, Y0 = math.floor(MinX), math.floor(MinY)
	local Combine = if typeof(Options.CombineType) == "EnumItem" then Options.CombineType else Enum.ImageCombineType.AlphaBlend
	local X1, Y1, X2, Y2, Stride = Clip(Self, X0, Y0, math.ceil(MaxX) - X0 + 1, math.ceil(MaxY) - Y0 + 1)
	if X1 then
		-- each destination pixel's centre back into the source image, sampled there (images.rs draw_transformed: the sample a byte, rounded,
		-- before it is combined: measured)
		R.DrawImageTransformed(ImagePixels(Self), Stride, KindOf(Combine, Options.AlphaBlendType), X1, Y1, X2, Y2, Source, Width, Height, Nearest, Position.X, Position.Y, C, S, SX, SY, Pivot.X, Pivot.Y)
		Written(Self)
	end
end)

-- (measured in a 0.747 client: a destroyed image reads as one transparent pixel, its Size 1, 1, and draws go on)
Method("EditableImage", "Destroy", function(Self)
	if R.ReleaseEditableImage then R.ReleaseEditableImage(Self) end
	local Data = ImageData(Self)
	RawSet(Self, "Size", Vector2.new(1, 1), true)
	Data.Pixels = nil R.PixelBytes(Self, 0)
	Data.Users = nil
end)
-- (measured: a rectangle past the image's edge "EditableImage:ReadPixelsBuffer expects position + size to be within EditableImage bounds", WritePixelsBuffer's too, and a buffer of another length than the rectangle's "EditableImage:WritePixelsBuffer expects buffer length to equal size.X * size.Y * 4 bytes")
local function Within(Self, Name, Position, Size)
	local Width, Height = ImageSize(Self)
	if Position.X < 0 or Position.Y < 0 or Position.X + Size.X > Width or Position.Y + Size.Y > Height then error(`EditableImage:{Name} expects position + size to be within EditableImage bounds`, 0) end
end
-- ReadPixelsBuffer's and WritePixelsBuffer's arguments, checked the Luau way before anything reads them (Studio 0.751, a play test's
-- client and server: tools/parity/probes/argument_checks_emulated.luau): too few "EditableImage:ReadPixelsBuffer expects 2 arguments",
-- then each in turn, the image counted as #1 ("invalid argument #2 to 'ReadPixelsBuffer' (Vector2 expected, got number)")
local function PixelArguments(Name, Kinds, Count, ...)
	if Count < #Kinds then
		error(`EditableImage:{Name} expects {#Kinds} arguments`, 0)
	end
	for Index, Kind in Kinds do
		local Value = select(Index, ...)
		if typeof(Value) ~= Kind then
			error(`invalid argument #{Index + 1} to '{Name}' ({Kind} expected, got {typeof(Value)})`, 0)
		end
	end
end
local ReadKinds = { "Vector2", "Vector2" }
local WriteKinds = { "Vector2", "Vector2", "buffer" }
Method("EditableImage", "ReadPixelsBuffer", function(Self, ...)
	PixelArguments("ReadPixelsBuffer", ReadKinds, select("#", ...), ...)
	local Position, Size = ...
	-- (a position below 0 and a size below 1 have texts of their own, before the bounds': Studio 0.751, a play test's client,
	-- studio_editable_image_edges.luau read-negative, read-zero-size)
	if Position.X < 0 or Position.Y < 0 then
		error("EditableImage:ReadPixelsBuffer expects position.X and position.Y to be greater than 0", 0)
	end
	if Size.X <= 0 or Size.Y <= 0 then
		error("EditableImage:ReadPixelsBuffer expects size.X and size.Y to be greater than 0", 0)
	end
	Within(Self, "ReadPixelsBuffer", Position, Size)
	local X, Y, W, H, Stride = Rectangle(Self, Position, Size)
	local Out = buffer.create(W * H * 4)
	local Pixels = ImagePixels(Self)
	for Row = 0, H - 1 do
		buffer.copy(Out, Row * W * 4, Pixels, ((Y + Row) * Stride + X) * 4, W * 4)
	end
	return Out
end)
Method("EditableImage", "WritePixelsBuffer", function(Self, ...)
	PixelArguments("WritePixelsBuffer", WriteKinds, select("#", ...), ...)
	local Position, Size, Source = ...
	if buffer.len(Source) ~= math.floor(Size.X) * math.floor(Size.Y) * 4 then error("EditableImage:WritePixelsBuffer expects buffer length to equal size.X * size.Y * 4 bytes", 0) end
	Within(Self, "WritePixelsBuffer", Position, Size)
	local X, Y, W, H, Stride = Rectangle(Self, Position, Size)
	local Pixels = ImagePixels(Self)
	for Row = 0, H - 1 do
		buffer.copy(Pixels, ((Y + Row) * Stride + X) * 4, Source, Row * W * 4, W * 4)
	end
	Written(Self)
end)
-- (measured in a 0.747 client: a Size whole numbers, cut down; under 1 "AssetService:CreateEditableImage expects size.X and size.Y to be positive", over 1024 "... to be less than 1024"; 512 by 512 by default)
local function CreateEditableImage(Settings, Copied)
	local Size = if type(Settings) == "table" and Settings.Size then Settings.Size else Vector2.new(512, 512)
	Size = Vector2.new(math.floor(Size.X), math.floor(Size.Y))
	if Size.X < 1 or Size.Y < 1 then error("AssetService:CreateEditableImage expects size.X and size.Y to be positive", 0) end
	if Size.X > 1024 or Size.Y > 1024 then error("AssetService:CreateEditableImage expects size.X and size.Y to be less than 1024", 0) end
	local Image = if R.CreateEditableImage then R.CreateEditableImage(Size.X, Size.Y, Copied) else Create("EditableImage")
	if not Image then return nil end
	RawSet(Image, "Size", Size, true)
	return Image
end
Method("AssetService", "CreateEditableImage", function(_, Settings)
	return CreateEditableImage(Settings, false)
end)
Method("AssetService", "CreateEditableImageAsync", function(_, Source, Settings)
	local Uri = if typeof(Source) == "Content" and Source.SourceType == Enum.ContentSourceType.Uri
		then Source.Uri
		elseif type(Source) == "number" then `rbxassetid://{Source}`
		elseif type(Source) == "string" then Source
		elseif typeof(Source) == "Content" and Source.SourceType == Enum.ContentSourceType.Opaque then R.OpaqueUri(Source) else nil
	local Width, Height, Pixels, Problem = R.CopiedImage(Source) -- ("... or as an object within the place")
	if Uri then
		if R.LiveFetches then
			local _, Failed = R.WaitEditableFile("image", Uri)
			Problem = Failed
		end
		if not Problem then
			Width, Height, Pixels, Problem = R.LoadImage(Uri)
		end
		if not Pixels then
			warn(`EditableImage: {Problem}; it starts blank`)
		end
	end
	local Image = CreateEditableImage(if Pixels then { Size = Vector2.new(Width, Height) } else Settings, true)
	if not Image then return nil end
	local Data = ImageData(Image)
	-- (a data-model copy's own file is drawn with mipmaps, which an image made from the copy has not: it shows a snapshot of its own)
	local Copied = typeof(Source) == "Content" and Source.SourceType == Enum.ContentSourceType.Opaque and string.sub(Uri or "", 1, 7) == "file://"
	Data.Source = if Copied then nil else Uri
	Data.Pixels = Pixels R.PixelBytes(Image, if Pixels then buffer.len(Pixels) else 0)
	return Image
end)

-- CreateSurfaceAppearanceAsync: each map an EditableImage's content (Roblox takes no other); an image
-- loaded from an asset and never written gives the map that asset, a written one its snapshot, and
-- the map follows its later writes.
local SURFACE_MAPS = {
	ColorMap = "ColorMapContent",
	NormalMap = "NormalMapContent",
	RoughnessMap = "RoughnessMapContent",
	MetalnessMap = "MetalnessMapContent",
	EmissiveMask = "EmissiveMaskContent",
}
Method("AssetService", "CreateSurfaceAppearanceAsync", function(_, Maps)
	local Surface = Create("SurfaceAppearance")
	for Key, Property in SURFACE_MAPS do
		local Map = Maps[Key]
		if Map == nil then
			continue
		end
		if typeof(Map) ~= "Content" or Map.SourceType ~= Enum.ContentSourceType.Object then
			error(`CreateSurfaceAppearanceAsync: {Key} must be an EditableImage's Content`, 0)
		end
		local Image = Map.Object
		local Data = ImageData(Image)
		local Shown = ImageData(Surface).Shown or {}
		Shown[Property] = Image
		ImageData(Surface).Shown = Shown
		Data.Users = Data.Users or {}
		Data.Users[R.ShowsImage(Surface)] = true
		local Drawn = if Data.Source then Content.fromUri(Data.Source) else Snapshot(Image)
		RawSet(Surface, Property, Drawn or Map, true)
	end
	return Surface
end)
-- (its maps read back the image's Content, as a client's do: measured, editable_image_content.luau)
for _, Property in SURFACE_MAPS do
	R.ContentGetter("SurfaceAppearance", Property, function(Self, Value)
		-- (asked only of one that shows an image: R.ContentGetter)
		local Image = ImageData(Self).Shown[Property]
		return if Image then Content.fromObject(Image) else Value
	end)
end

-- CreateDataModelContentAsync: an EditableMesh's or EditableImage's Content made into one of its own, a copy of the object
-- as it is (measured in a 0.747 client, tools/parity/probes/data_model_content.luau): it yields, then answers
-- Enum.CreateContentResult.Success and an Opaque Content (no Uri and no Object; each call's is its own), which
-- CreateMeshPartAsync, CreateEditableMeshAsync and image properties take, and which later edits of the object (or its
-- Destroy) do not reach; any other Content is refused, and so is a mesh without faces. Offline nothing is uploaded, so the
-- other results (PermissionDenied, UploadFailed, ...) never come.
Method("AssetService", "CreateDataModelContentAsync", function(_, Source)
	local Object = if typeof(Source) == "Content" and Source.SourceType == Enum.ContentSourceType.Object then Source.Object else nil
	local Uri
	if Object and Object.ClassName == "EditableMesh" then
		local Problem
		Uri, Problem = R.MeshCopy(Object)
		if not Uri then
			error(Problem, 0)
		end
	elseif Object and Object.ClassName == "EditableImage" then
		local Data = ImageData(Object)
		local Drawn = if Data.Source then Content.fromUri(Data.Source) else Snapshot(Object, true)
		Uri = if Drawn then Drawn.Uri else ""
	else
		error("The input content type is not supported by AssetService::CreateDataModelContentAsync yet!", 0)
	end
	task.wait()
	return Enum.CreateContentResult.Success, R.OpaqueContent(Uri)
end)

-- Any other Content property that takes an image shows an EditableImage too (Roblox's EditableImage reference: "EditableImage can be used in any Content property which takes an image, such as ImageLabel.ImageContent or MeshPart.TextureContent", by Content.fromObject): the string id the property's Content view
-- writes holds the image's asset while it is never written, else a snapshot of its pixels, and follows its later writes as a SurfaceAppearance's maps do. A script reads the property back as a client does (measured in a 0.747 client, 13 properties: tools/parity/probes/editable_image_content.luau): the image's Content (written or destroyed since), and "" for
-- the string id; assigning either property anything else drops the image.
local IMAGE_CONTENT = {
	ImageLabel = { ImageContent = "Image" },
	ImageButton = { ImageContent = "Image", HoverImageContent = "HoverImage", PressedImageContent = "PressedImage" },
	ImageHandleAdornment = { ImageContent = "Image" },
	Decal = { ColorMapContent = "Texture", TextureContent = "Texture" },
	MeshPart = { TextureContent = "TextureID" },
	FileMesh = { TextureContent = "TextureId" },
	ParticleEmitter = { TextureContent = "Texture" },
	Beam = { TextureContent = "Texture" },
	Trail = { TextureContent = "Texture" },
	-- (a Content.fromObject written to either of these two reads back as that Content: a Studio 0.751 play test's client, recording
	-- eng-api-2/studio-untested/parity/studio_untested_client; the pages say "Only asset URIs are supported", which Studio does not
	-- enforce on a write)
	BackpackItem = { TextureContent = "TextureId" },
	ClickDetector = { CursorIconContent = "CursorIcon" },
}
local function ShownImage(Self, Key) local Held = Images[Self] or R.Kept(Self) return Held and Held.Shown and Held.Shown[Key] end
local function Unshow(Self, Sibling)
	-- (an instance's Shown holds the images it shows. An image's Users holds no instance, only the
	-- slots of those that were given it, so an instance and then its images are freed once nothing
	-- else holds them. A slot whose instance shows the image no more, or is another by now, is
	-- dropped when the image is written next: TakeSnapshots)
	local Previous = ShownImage(Self, Sibling)
	if Previous then
		ImageData(Self).Shown[Sibling] = nil
	end
end
local TakesImages
do
	local Wrapped = {}
	function TakesImages(ClassName, Properties)
		for Property, Sibling in Properties do
			ContentSetter(ClassName, Property, function(Self, Value)
				Unshow(Self, Sibling)
				local Kind = if typeof(Value) == "Content" then Value.SourceType else nil
				if Kind == Enum.ContentSourceType.Opaque then
					-- a data-model copy of an image (a mesh's draws nothing here): no later write reaches it
					local Uri = R.OpaqueUri(Value)
					if Uri == "" or string.find(Uri, "/mesh-copies/", 1, true) then
						return Value
					end
					local Shown = ImageData(Self).Shown or {}
					Shown[Sibling] = Value
					ImageData(Self).Shown = Shown
					R.ShowsImage(Self)
					return Content.fromUri(Uri)
				elseif Kind ~= Enum.ContentSourceType.Object then
					return Value
				end
				local Image = Value.Object
				if typeof(Image) ~= "Object" or not Image:IsA("EditableImage") then
					return Value
				end
				local Data = ImageData(Image)
				local Shown = ImageData(Self).Shown or {}
				Shown[Sibling] = Image
				ImageData(Self).Shown = Shown
				Data.Users = Data.Users or {}
				Data.Users[R.ShowsImage(Self)] = true
				return (if Data.Source then Content.fromUri(Data.Source) else Snapshot(Image)) or Value
			end)
			R.ContentGetter(ClassName, Property, function(Self, Value)
				local Shown = ShownImage(Self, Sibling)
				return if not Shown then Value elseif typeof(Shown) == "Content" then Shown else Content.fromObject(Shown)
			end)
			if not Wrapped[ClassName .. "." .. Sibling] then
				Wrapped[ClassName .. "." .. Sibling] = true
				ContentSetter(ClassName, Sibling, function(Self, Value) Unshow(Self, Sibling) return Value end, true)
				R.ContentGetter(ClassName, Sibling, function(Self, Value) return if ShownImage(Self, Sibling) then "" else Value end)
			end
		end
	end
end
for ClassName, Properties in IMAGE_CONTENT do
	TakesImages(ClassName, Properties)
end

-- Lighting: the sun and moon by ClockTime (a view of TimeOfDay's second, services/clock.rs) and GeographicLatitude: the sun circles the Z
-- axis on a circle tilted latitude less its declination, 23.5 degrees turned by the clock's share of a 365.25-day year (a Studio 0.751 play
-- test's client and server, 12 pairs to 5 decimals: studio_lighting_time.luau; 365 or 365.2422 days fit alike); the moon mirrors it in X, Y
local function SunDirection(Self)
	local Clock = Self.ClockTime
	local HourAngle, Tilt = (Clock - 12) / 24 * math.pi * 2, math.rad((RawGet(Self, "GeographicLatitude") or 0) - 23.5 * math.cos(Clock / 24 / 365.25 * math.pi * 2))
	return Vector3.new(-math.sin(HourAngle) * math.cos(Tilt), math.cos(HourAngle) * math.cos(Tilt), math.sin(Tilt))
end
Method("Lighting", "GetSunDirection", SunDirection)
Method("Lighting", "GetMoonDirection", function(Self)
	local Sun = SunDirection(Self)
	return Vector3.new(-Sun.X, -Sun.Y, Sun.Z)
end)
-- Lighting's GetMinutesAfterMidnight and SetMinutesAfterMidnight are services/clock.rs's, with TimeOfDay
-- and ClockTime: one second of the day (measured in Roblox 0.747, a server and a client).

-- Player
Method("Player", "GetMouse", function()
	-- the PlayerMouse, made on the first call (world/mouse.rs)
	local Mouse = R.Mouse
	if Mouse == nil then
		Mouse = R.PlayerMouse()
		R.Mouse = Mouse
	end
	return Mouse
end)
-- Groups: the offline player is in none (false, rank 0, role Guest), the Async methods as the older ones; the six share the ids a player was asked about, and the first call naming a group yields (a client asks the web), later ones answer at once (measured in a 0.747 client and server: parity loopback/player_groups)
for Member, Answer in { IsInGroup = false, IsInGroupAsync = false, GetRankInGroup = 0, GetRankInGroupAsync = 0, GetRoleInGroup = "Guest", GetRoleInGroupAsync = "Guest" } do
	Method("Player", Member, function(Self, GroupId)
		local Id, Message = R.Int64Argument(GroupId, 1)
		if typeof(Self) ~= "Instance" or not Self:IsA("Player") then error(`Expected ':' not '.' calling member function {Member}`, 0) elseif not Id then error(Message, 0) end
		local Data = R.Kept(Self, true) Data.Groups = Data.Groups or {}
		if not Data.Groups[Id] then task.wait() Data.Groups[Id] = true end return Answer
	end)
end
-- Friends: IsFriendsWith, GetFriendsOnline, their Async names, GetFriendsInServerAsync and GetFriendsInUniverseAsync are at
-- this file's end, where they move no line (warning traces name this file's lines). The offline player has no friends:
-- false and empty lists, after the checks and the wait a client's question of the web makes
Method("Player", "HasAppearanceLoaded", function()
	return true
end)
-- RequestStreamAroundAsync and GetCameraState raise on a client and on a server as a play test does when streaming is off and Workspace.AuthorityMode is not Server (recorded with our own automation tool, RUI-KEYS's api_calls_client and api_calls_server); RequestStreamAroundAsync returns immediately in a run with the whole place already loaded; a streaming server's waits while what is around the place goes to the player's client (world/gravity.rs request_focus). Under Server Authority GetCameraState answers a new table each call (world/camera_state.rs); a client asking of another player, or a server before a client's camera came, is not measured.
Method("Player", "RequestStreamAroundAsync", function(Self, Position) if not workspace.StreamingEnabled then error("Workspace.StreamingEnabled is false, cannot RequestStreamAroundAsync", 0) end if R.Side == "server" and typeof(Position) == "Vector3" then R.StreamAround(Self, Position) task.wait() task.wait() task.wait() end end) do local CameraStateBefore = R.Unemulated("Player", "GetCameraState") Method("Player", "GetCameraState", function(Self, ...) if workspace.AuthorityMode ~= Enum.AuthorityMode.Server then error("GetCameraState requires Server Authority to be enabled", 0) end local At, FieldOfView, Size = R.CameraState(Self) if At then return { CFrame = At, FieldOfView = FieldOfView, ViewportSize = Size } end return CameraStateBefore(Self, ...) end) end
-- Player:Kick on a client: its own player's connection closes at once and the client goes on alone (loopback/mod.rs kicked_itself); another player is refused, and a message that is no string warns (measured: tools/parity/probes/loopback/own_kick.luau). A server's is server.luau's; an edit run's reports itself.
Method("Player", "Kick", function(Self, Message) if R.Side ~= "client" then Missing("Player", "Kick") return end if Self ~= R.LocalPlayer() then error("Cannot kick a non-local Player from a LocalScript", 0) end if Message ~= nil then StringParam.Read(Message, 1) end R.CloseConnection() end)
Method("Player", "GetJoinData", function()
	return {}
end)
Method("Player", "IsVerified", function() if not game:GetService("RunService"):IsServer() then error("isVerified() can only be called by the backend server", 0) end
	return false
end)
-- (both return nothing, as their pages' `()` says and the calls answer in the recording automation/loopback/player_prompts; the
-- appearance cache and the age check prompt are Roblox's web and UI. PromptAgeCheck: "When called from a LocalScript, it must target
-- the Players.LocalPlayer", the recording's words on another player)
Method("Player", "ClearCachedAvatarAppearance", function() end)
Method("Player", "PromptAgeCheck", function(Self)
	if R.Side == "client" and Self ~= R.LocalPlayer() then
		error("Player:PromptAgeCheck() must prompt the LocalPlayer when called from a local script.", 0)
	end
end)
Method("Player", "GetNetworkPing", function()
	return 0.05
end)

-- (HttpService JSON and requests are Rust: services/mod.rs)

local ContentIdArg -- ContentProvider (ContentIdArg, a method's ContentId argument, is defined at this file's end: it moves no line)
-- Preload each Animation and Sound among the items and their descendants, the images and meshes others name, and direct content ids.
Method("ContentProvider", "PreloadAsync", function(_, Items, Callback)
	if type(Callback) ~= "function" then Callback = nil end -- Some arguments convert to a null function.
	local Wait, Assets, Never, Ready, Separate, ResponseFrame, Image, Pending, Detached, Number, Direct = R.PreloadAssets(Items, Callback and coroutine.isyieldable())
	if Pending and (Detached or coroutine.isyieldable()) then return R.AwaitPreload(Pending, Callback, Detached, Number, Direct) end
	if Never and not coroutine.isyieldable() then error("thread is not yieldable", 0) end
	if Image and coroutine.isyieldable() then return R.WaitImage(Assets, Callback, Image) elseif ResponseFrame and coroutine.isyieldable() then return R.WaitRegistered(Items, Assets, Callback, Ready, ResponseFrame) end
	if Ready then
		task.defer(coroutine.running())
		coroutine.yield()
		for _, Entry in Ready do
			R.FinishPreload(Entry[1], true)
			task.spawn(Callback, Entry[1], EnumItem("AssetFetchStatus", "Success"))
		end
	end
	if Wait and Wait > 0 then
		if ResponseFrame then R.WaitPreload() else task.wait(Wait) end
	elseif coroutine.isyieldable() and Direct then
		task.wait() -- (a content id is fetched: a frame here, not measured. With nothing to load, an empty list or instances, a 0.747 client and
	end -- server return at once, where the thread can yield or not: no frame passes, a task.defer before has not run; yield_refused.luau)
	-- The caller can change Items during the wait. The asset lists already
	-- contain the ids in this request, including repeated ids.
	for _, Held in Assets do
		for _, Entry in Held do
			R.FinishPreload(Entry[1], Entry[2], Number)
			local Final = if Entry[2] then "Success" else "Failure"
			if Callback then
				local Status = EnumItem("AssetFetchStatus", Final)
				if Separate then task.spawn(Callback, Entry[1], Status) else Callback(Entry[1], Status) end
			end
		end
	end
	if Never then coroutine.yield() end -- (a server never ends an image's fetch: no callback, no status; studio_preload_files.luau)
end)
Getter("ContentProvider", "RequestQueueSize", function()
	return R.FetchQueueSize()
end)
Method("ContentProvider", "GetAssetFetchStatus", function(_, ContentId)
	return EnumItem("AssetFetchStatus", R.FetchStatus(ContentIdArg(ContentId)))
end)

-- Numeric requests publish a sequence root before the file arrives (animation/source).
-- The first call waits for the file. Other calls can already read that same root.
Method("KeyframeSequenceProvider", "GetKeyframeSequenceAsync", function(_, AssetId)
	if type(AssetId) ~= "string" then
		ContentIdArg(AssetId)
	end
	local Sequence, Message, BeforeAnimation = R.KeyframeSequence(tostring(AssetId), true)
	if BeforeAnimation then
		R.WaitPreload()
	elseif Sequence == nil and not Message then
		Sequence, Message = R.WaitProviderFile(tostring(AssetId), true)
	end
	if not Sequence then
		error(Message, 0)
	end
	return Sequence
end)

-- AnimationClipProvider:GetAnimationClipAsync: the same for the clip as it is, a KeyframeSequence or a
-- CurveAnimation (measured in Studio 0.747: an id that is no string raises "Unable to cast double to
-- ContentId"; the message of an id that does not load is this engine's own).
Method("AnimationClipProvider", "GetAnimationClipAsync", function(_, AssetId)
	if AssetId == nil then
		error("Argument 1 missing or nil", 0)
	end
	if type(AssetId) ~= "string" then
		ContentIdArg(AssetId)
	end
	local Clip, Message, BeforeAnimation = R.AnimationClip(AssetId, true)
	if BeforeAnimation then
		R.WaitPreload()
	elseif Clip == nil and not Message then
		Clip, Message = R.WaitProviderFile(AssetId, false)
	end
	if Clip == false then
		-- (measured: the id of a registered instance that is no clip never answers)
		coroutine.yield()
	end
	if not Clip then
		error(Message, 0)
	end
	return Clip
end)

-- TextService: family metadata of a font family asset / json path
Method("TextService", "GetFamilyInfoAsync", function(_, AssetId)
	local Id = ContentIdArg(AssetId)
	local Name, Known = R.FamilyInfo(Id)
	local Faces = {}
	if not Known then
		-- (an asset's family file is not read here: its name and faces are stand-ins)
		Missing("TextService", `GetFamilyInfoAsync of {Id} (its name and faces)`)
	end
	for _, Face in Known or { { "Regular", "Normal" } } do
		local Weight, Style = Face[1], Face[2]
		-- (named as Roblox's family files name them: "Semi Bold", "Semi Bold Italic", "Italic", "Black")
		local FaceName = if Weight == "Heavy" then "Black" else string.gsub(Weight, "(%l)(%u)", "%1 %2")
		if Style == "Italic" then FaceName = if Weight == "Regular" then "Italic" else `{FaceName} Italic` end
		table.insert(Faces, { Name = FaceName, Weight = EnumItem("FontWeight", Weight), Style = EnumItem("FontStyle", Style) })
	end
	return { Name = Name or string.match(Id, "([^/]+)%.json$") or Id, Faces = Faces }
end)

-- SharedTableRegistry: a name holds one SharedTable, made on the first Get (measured in Studio 2026-10-23: a
-- fresh name returns a SharedTable, the same one on every call; SetSharedTable registers a given one, and nil
-- removes the name). SetSharedTable takes nothing else (Studio 0.748: "Unable to cast double to SharedTable", a
-- table named an Array or a Dictionary). SharedTables are userdata (lua/shared_table.rs), and each Get returns a new
-- handle of the name's table, == to the others but not rawequal (Studio 0.748, a playing client).
--
-- A name is cast to a string as a client casts it (Studio 0.748, a playing client; StringParam): a string as it is (a NUL and 70,000
-- bytes kept), a number as `%.20g` writes it (0.1 is "0.10000000000000000555", 2^63 "9223372036854775808", -0 "-0",
-- 1e-310 "9.9999999999999694493e-311"), NaN "NAN" and the infinities "INF" and "-INF". Anything else warns with the
-- script's stack ("argument #1 expects a string, but boolean was passed") and is then named as the engine writes that type:
-- a table "{}", an Instance "Instance", a function "function", a thread, an Enum or a newproxy "nil", an EnumItem its Name, a
-- Vector3 with nine digits a component ("0.100000001, 0.333333343, 2" where tostring gives "0.10000000149011612, ...";
-- "NAN, INF, -INF"), the rest as tostring writes it (a boolean, a CFrame, a Color3, a UDim2 and every other datatype tried).
-- The number and the Vector3 are written in Rust (lua/convert.rs cast_text), where a subnormal keeps its digits in the
-- scripts' float mode. A buffer is named by its contents and every SharedTable by one name, neither of which any text tried
-- reached ("abc", "", "{}", tostring, JSONEncode's, base64, hex, ...): here keys no string can be. nil raises "Argument 1
-- missing or nil", and SetSharedTable checks its value first (SetSharedTable(nil, 5) raises the cast).
local SharedTableName = newproxy()
local BufferNames = setmetatable({}, { __mode = "v" }) -- (a content's name lives while SharedTables holds it)
local BufferRegistryName = R.BufferRegistryName -- (the contents as a string, charged as one the script built: shared_table.rs)
local function RegistryName(Name)
	local Type = typeof(Name)
	if Type ~= "SharedTable" and Type ~= "buffer" then
		return StringParam.Read(Name, 1)
	end
	WarnStringParam(Name, 1)
	if Type == "SharedTable" then
		return SharedTableName
	else
		local Contents = BufferRegistryName(Name)
		local Found = BufferNames[Contents]
		if Found == nil then
			Found = newproxy()
			BufferNames[Contents] = Found
		end
		return Found
	end
end


-- A table the registry holds is marked, as a client marks it (lua/shared_table.rs `Shared::mark`, measured: the table Set
-- gets, also when its name then raises, and the one a Get makes).
local SharedTables = {}
local SharedTableHandle = R.SharedTableHandle
local MarkSharedTable = R.MarkSharedTable
Method("SharedTableRegistry", "GetSharedTable", function(_, Name)
	Name = RegistryName(Name)
	local Found = SharedTables[Name]
	if Found == nil then
		Found = SharedTable.new()
		MarkSharedTable(Found)
		SharedTables[Name] = Found
	end
	return SharedTableHandle(Found)
end)
Method("SharedTableRegistry", "SetSharedTable", function(_, Name, Value)
	if Value ~= nil and typeof(Value) ~= "SharedTable" then
		-- (a table by its raw length: a client runs no __len here, measured)
		error(`Unable to cast {R.CastName(Value)} to SharedTable`, 0)
	end
	MarkSharedTable(Value)
	SharedTables[RegistryName(Name)] = Value
end)

-- (CollectionService:GetAllTags is Rust: services/mod.rs)

-- GuiService.TopbarInset: the top bar's band right of Roblox's buttons (R.TopbarStart: services/mod.rs TopBar)
Getter("GuiService", "TopbarInset", function()
	if Options.TopbarInset > 0 then
		return Rect.new(R.TopbarStart(), 0, (R.Screen()) - Options.SafeLeft - Options.SafeRight, Options.TopbarInset)
	end
	return Rect.new(0, 0, 0, 0)
end)

local InsetArea -- GuiService:GetInsetArea(insets): the area a ScreenGui of those insets lays out in, as a Rect; InsetArea, at the
-- end of this file (it casts the argument with CastEnum, defined below), is the measured rule (a panel's backdrop sizes itself
-- from it).
Method("GuiService", "GetInsetArea", function(_, Insets)
	return InsetArea(Insets)
end)

-- Marketplace / Policy / social stubs (LocalizationService, LocalizationTable and Translator are services/localization.rs)
local function GetProductInfo(_, AssetId, InfoType)
	Missing("MarketplaceService", "GetProductInfo (mocked)")
	return {
		Name = `Product {AssetId}`,
		Description = "",
		PriceInRobux = 0,
		IsForSale = true,
		IsPublicDomain = false,
		IsLimited = false,
		IsLimitedUnique = false,
		IconImageAssetId = 0,
		AssetId = AssetId,
		ProductId = AssetId,
		Creator = { Name = "Roblox", CreatorType = "Group", Id = 1 },
		ProductType = if InfoType then InfoType.Name else "Asset",
		Remaining = 0,
		Sales = 0,
	}
end
Method("MarketplaceService", "GetProductInfo", GetProductInfo)
Method("MarketplaceService", "GetProductInfoAsync", GetProductInfo)
for _, Name in { "UserOwnsGamePassAsync", "PlayerOwnsAsset", "PlayerOwnsBundle" } do
	Method("MarketplaceService", Name, function()
		return false
	end)
end
-- (Owned "whether the player purchased the pass", Active "whether the player currently has access through a purchase or an active
-- trial"; StartTime and EndTime are "included while a trial is active", which no pass here has: Roblox's page on passes)
Method("MarketplaceService", "GetPassOwnershipAsync", function()
	return { Owned = false, Active = false }
end)
-- (in a place of no experience, GameId 0, the web answers "HTTP 404 (Not Found)" after its wait: a Studio play test's client, 0.751,
-- tools/parity/probes/studio_place_web_answers.luau)
Method("MarketplaceService", "GetDeveloperProductsAsync", function()
	if game.GameId == 0 then
		if not coroutine.isyieldable() then
			error("thread is not yieldable", 0)
		end
		task.wait(0.2)
		error("HTTP 404 (Not Found)", 0)
	end
	Missing("MarketplaceService", "GetDeveloperProductsAsync") return EmptyPages()
end)
-- (a package id no asset has, 0 or less: "HTTP 404" after the web's wait, measured likewise)
do
	local Stand = R.Unemulated("AssetService", "GetAssetIdsForPackageAsync")
	Method("AssetService", "GetAssetIdsForPackageAsync", function(Self, PackageId, ...)
		if PackageId <= 0 then
			if not coroutine.isyieldable() then
				error("thread is not yieldable", 0)
			end
			task.wait(0.2)
			error("HTTP 404", 0)
		end
		return Stand(Self, PackageId, ...)
	end)
end
for _, Name in { "PromptPurchase", "PromptProductPurchase", "PromptGamePassPurchase", "PromptPremiumPurchase", "PromptBundlePurchase" } do -- (PromptSubscriptionPurchase: at the end)
	Method("MarketplaceService", Name, function() Missing("MarketplaceService", Name) end)
end

Method("PolicyService", "GetPolicyInfoForPlayerAsync", function(_, Player) if typeof(Player) == "Instance" and not Player:IsA("Player") then error("Instance was not a player", 0) end -- (a playing 0.747 client's whole table offline, measured 2026-11-26; an offline server raised "Http request failed to get policy info.")
	return {
		AllowedExternalLinkReferences = {},
		AreAdsAllowed = true, ArePaidRandomItemsRestricted = false,
		IsContentSharingAllowed = true, IsEligibleToPurchaseCommerceProduct = false,
		IsEligibleToPurchaseSubscription = true, IsEndlessContentAutoplayAllowed = true,
		IsEndlessContentLoadAllowed = true, IsPaidItemTradingAllowed = true,
		IsPhotoToAvatarAllowed = false, IsSubjectToChinaPolicies = false,
		IsThirdPartyAccountLinkingAllowed = true,
	}
end)
Method("BadgeService", "UserHasBadgeAsync", function()
	return false
end)
-- (a badge id that is not positive: "Invalid badgeId" at once, a Studio play test's sides alike, 0.751: studio_web_answers)
Method("BadgeService", "GetBadgeInfoAsync", function(_, BadgeId)
	if type(BadgeId) == "number" and BadgeId <= 0 then
		error("Invalid badgeId", 0)
	end
	Missing("BadgeService", "GetBadgeInfoAsync")
	if coroutine.isyieldable() then
		task.wait(0.2)
	end
	return { Name = "Badge", Description = "", IconImageId = 0, IsEnabled = true }
end)
Method("GroupService", "GetGroupInfoAsync", function()
	return R.NoWeb("GroupService:GetGroupInfoAsync() failed because HTTP unknown error (HttpError: ConnectFail)", 2) -- (R.NoWeb, below)
end)
Method("GroupService", "GetGroupsAsync", function()
	return {}
end)
-- Studio's answers for an offline player (an empty test place, 2026-10-23): no upcoming events, and a player who is in no group
Method("GroupService", "GetRolesInGroupAsync", function()
	return { IsMember = false, Roles = {} }
end)
Method("SocialService", "GetUpcomingExperienceEventsAsync", function()
	return {}
end)
Method("SocialService", "CanSendGameInviteAsync", function()
	return false
end)
Method("SocialService", "CanSendCallInviteAsync", function()
	return false
end)
-- (a server's GetPartyAsync, our automation tool's recording automation/loopback/social_sides: "" and "not-a-party" raise this before any
-- request, an id shaped as a UUID is asked of Roblox's web; offline, no party has it)
Method("SocialService", "GetPartyAsync", function(_, PartyId)
	if not string.match(PartyId, "^%x%x%x%x%x%x%x%x%-%x%x%x%x%-%x%x%x%x%-%x%x%x%x%-%x%x%x%x%x%x%x%x%x%x%x%x$") then
		error("SocialService:GetPartyAsync Received invalid party id.", 0)
	end
	return {}
end)
Getter("VRService", "VREnabled", function()
	return false
end)
Method("TeleportService", "GetLocalPlayerTeleportData", function()
	return nil
end)
-- (a setting's name read as a client reads a string parameter, its value copied as an event copies one at the write and at each
-- read: measured, teleport_calls.luau)
Method("TeleportService", "GetTeleportSetting", function(Self, Setting) local Kept = (R.Kept(Self) or {})[StringParam.Read(Setting, 1)]
	return if Kept then R.Copied(Kept[1]) else nil
end)
Method("TeleportService", "SetTeleportSetting", function(Self, Setting, Value)
	if Value == nil then error("Argument 2 missing or nil", 0) end
	R.Kept(Self, true)[StringParam.Read(Setting, 1)] = Pack(R.Copied(Value))
end)
-- UserGameSettings (UserSettings().GameSettings): a client whose settings are as they start
for _, Name in { "GetOnboardingCompleted", "InFullScreen", "InStudioMode" } do
	Method("UserGameSettings", Name, function()
		return false
	end)
end
-- the camera's vertical multiplier: 1, or -1 when the player inverts it (measured in Studio 0.748: 1 by default)
Method("UserGameSettings", "GetCameraYInvertValue", function()
	return 1
end)
for _, Name in { "SetCameraYInvertVisible", "SetGamepadCameraSensitivityVisible", "SetOnboardingCompleted" } do
	Method("UserGameSettings", Name, function() if Name == "SetOnboardingCompleted" then Missing("UserGameSettings", Name) end end) -- (the other two only show options in Roblox's own settings menu, which no script reads)
end
-- AnalyticsService's Log methods: defined at this file's end, with their argument casts (the events go to the creator's analytics
-- dashboard; nothing a script can read changes but their warning: Roblox's AnalyticsService documentation, measured in a 0.747
-- playing client and a server)
-- (SoundService:PlayLocalSound is Rust: engine::world reports the play)

-- Remotes never reach a server offline; invocations yield forever like a dropped connection.
Method("RemoteFunction", "InvokeServer", function(Self, ...)
	R.Sendable(select("#", ...) + 1, ...) if not coroutine.isyieldable() then error("thread is not yieldable", 0) end if Self.Parent then Missing("RemoteFunction", `InvokeServer ({Self:GetFullName()}) never returns offline`) end -- (the arguments, then the refusal: tools/parity/probes/remote_call_order.luau)
	return coroutine.yield()
end)
Method("BindableFunction", "Invoke", function(Self, ...)
	local Callback = R.GetCallback(Self, "OnInvoke")
	if not Callback or not coroutine.isyieldable() then -- (where the thread cannot yield: R.InvokeApart, at the end)
		if Callback then return R.InvokeApart(Self, Callback, ...) elseif not coroutine.isyieldable() then error("thread is not yieldable", 0) end repeat R.InvokeWaits(Self, coroutine.running()) coroutine.yield() Callback = R.GetCallback(Self, "OnInvoke") until Callback
	end
	if Self:GetActor() then
		Charge(Cost.ActorInvoke) -- (a call into an Actor's VM: 1.0 us in Studio)
	end
	-- (copied as Roblox copies them: lua/bindable.rs; the callback on a thread of its own: R.InvokeOwn, at the end)
	return R.InvokeCopied(R.InvokeOwn(Self, Callback, R.CopiedArguments(...)))
end)

-- LogService:Output, Info, Warn, Error and Log: a line of their MessageType (Output: print's, Info: MessageInfo, Warn: warn's,
-- Error: an error line, then a thrown error table), its `{key}` placeholders filled from the context. Measured in a playing
-- client (Studio 0.744; a server's game script took the same lines and order) beside Roblox's LogService documentation.
-- A placeholder runs from `{` to the next `}` and takes the context's value at that text (the table's own lookup: a
-- metatable's __index answers), written as tostring writes it (an Instance its Name); a key the context lacks keeps its
-- placeholder; `{{` and `}}` write one brace, and a lone `}` stays. Without a context table (none, or a number, a string, an
-- Instance) the message is left as it is, braces included.
local function LogRender(Template, Context)
	local Out = {}
	local Index, Length = 1, #Template
	while Index <= Length do
		local Next = string.find(Template, "[{}]", Index)
		if not Next then
			table.insert(Out, string.sub(Template, Index))
			break
		end
		table.insert(Out, string.sub(Template, Index, Next - 1))
		local Brace = string.sub(Template, Next, Next)
		if string.sub(Template, Next + 1, Next + 1) == Brace then
			table.insert(Out, Brace)
			Index = Next + 2
		elseif Brace == "}" then
			table.insert(Out, "}")
			Index = Next + 1
		else
			local Close = string.find(Template, "}", Next + 1, true)
			if not Close then
				table.insert(Out, string.sub(Template, Next))
				break
			end
			local Value = Context[string.sub(Template, Next + 1, Close - 1)]
			table.insert(Out, if Value == nil then string.sub(Template, Next, Close) else tostring(Value))
			Index = Close + 1
		end
	end
	return table.concat(Out)
end

-- The context as MessageOut and a thrown error carry it (measured): a new table each time, the given table's own keys (not a
-- metatable's) with their values copied. A context whose keys are all strings keeps its values' types: a function becomes
-- "<function>", an Instance its full name, a table a copy of its own (its keys as they are), and one that holds itself its
-- tostring text; a thread, an Enum and a plain userdata are left out, other values (numbers, strings, datatypes, EnumItems,
-- buffers) kept. A context with any other key (an array part, a number key) keeps strings, numbers and booleans and writes
-- every other value as tostring does (an Instance its Name, a Vector3 "1, 2, 3", a table "table: 0x..."). A number key becomes
-- its whole part's text (2.7 "2"; past int32's range "-2147483648"), a string key of the same text wins over it, other keys are
-- left out.
local function LogContextValue(Value, Path)
	local Kind = typeof(Value)
	if Kind == "function" then
		return "<function>"
	elseif Kind == "Instance" then
		return Value:GetFullName()
	elseif Kind == "table" then
		if Path[Value] then
			return nil, true
		end
		Path[Value] = true
		local Copy = {}
		for Key, Item in next, Value do
			local Converted, Cycle = LogContextValue(Item, Path)
			if Cycle then
				return nil, true
			end
			if Converted ~= nil then
				Copy[Key] = Converted
			end
		end
		Path[Value] = nil
		return Copy
	elseif Kind == "thread" or Kind == "Enum" or Kind == "userdata" then
		return nil
	end
	return Value
end
local function LogContext(Given)
	local Mixed = false
	for Key in next, Given do
		if type(Key) ~= "string" then
			Mixed = true
			break
		end
	end
	local Out, Numbered = {}, {}
	for Key, Value in next, Given do
		local Kind = type(Key)
		if Kind == "string" or Kind == "number" then
			local Converted, Cycle
			if Mixed then
				local ValueKind = type(Value)
				Converted = if ValueKind == "string" or ValueKind == "number" or ValueKind == "boolean" then Value else tostring(Value)
			else
				Converted, Cycle = LogContextValue(Value, {})
				if Cycle then
					Converted = tostring(Value)
				end
			end
			if Converted ~= nil then
				if Kind == "string" then
					Out[Key] = Converted
				else
					local Text = if Key == Key and Key > -2147483649 and Key < 2147483648
						then string.format("%d", if Key < 0 then math.ceil(Key) else math.floor(Key))
						else "-2147483648"
					Numbered[Text] = Converted
				end
			end
		end
	end
	for Text, Value in Numbered do
		if Out[Text] == nil then
			Out[Text] = Value
		end
	end
	return Out
end

Method("LogService", "GetLogHistory", function()
	return R.LogHistory()
end)

-- The thrown error's tostring (measured): its message when that is a string or a number, else "Error occurred"
local function LogErrorText(Self)
	local Message = rawget(Self, "message")
	local Text = if type(Message) == "string" then Message elseif type(Message) == "number" then tostring(Message) else "Error occurred"
	R.LogErrorText(Text, rawget(Self, "context"))
	return Text
end

-- One line: the message checked (`Position`: its argument's place counting the service, 2 or 3), written and its placeholders
-- filled; the line logged with a copy of the context, unless `Quiet`. Returns the text and the template.
local function LogLine(Kind, Message, Given, Position, Quiet)
	if Message == nil then
		error(`Argument {Position} missing or nil`, 0)
	end
	-- (the message as text, read as any string parameter is (StringParam: measured, Studio 0.748, a playing client: 0.1 is
	-- "0.10000000000000000555", 1e-310 "9.9999999999999694493e-311"; a boolean, a table, an Instance, a function, an Enum and a
	-- Vector3 warn with the script's stack, "argument #1 expects a string, but boolean was passed", and are written "true", "{}",
	-- "Instance", "function", "nil" and "0.100000001, 0.333333343, 2"))
	local Template = StringParam.Read(Message, Position - 1)
	local Context = if type(Given) == "table" then Given else nil
	local Text = if Context then LogRender(Template, Context) else Template
	if not Quiet then
		R.LogLine(Kind, Text, if Context then LogContext(Context) else nil)
	end
	Charge(Cost.LogCall)
	return Text, Template, Context
end

-- The error table, thrown (measured): `message` (the text), `template` (the message as given), `context` (a copy of its own; an
-- empty table without one), `stack` ("Stack Begin", a `Script '<chunk>', Line <n>` line per frame of the calling script, "Stack
-- End"), and a metatable of its own whose __tostring gives the message. Nothing is logged at the call: a table a script catches
-- logs nothing, one no script catches logs its message with its context, then its stack (Engine::uncaught_log_error). Studio
-- 0.751, three sessions of a play test's client and server: logservice_methods.luau `thrown 0`, `uncaught`, `rethrown` (0.744
-- logged the line at the call).
local function LogError(Message, Given, Position)
	local Text, Template, Context = LogLine("error", Message, Given, Position, true)
	local Thrown = {}
	Thrown.message = Text
	Thrown.stack = R.LogStack(debug.traceback())
	Thrown.template = Template
	Thrown.context = if Context then LogContext(Context) else {}
	setmetatable(Thrown, { __tostring = LogErrorText })
	error(Thrown, 0)
end

for Member, Kind in { Output = "print", Info = "info", Warn = "warn" } do
	Method("LogService", Member, Priced(function(Self, Message, Context)
		LogLine(Kind, Message, Context, 2)
	end))
end
Method("LogService", "Error", Priced(function(Self, Message, Context)
	LogError(Message, Context, 2)
end))
-- Log(messageType, message, context): an EnumItem of MessageType, its name or its value (measured: "MessageInfo" and 1 are
-- MessageInfo; another enum's item "Unable to cast Material to MessageType", 7 "Unable to cast double to MessageType")
local LogKinds = { MessageOutput = "print", MessageInfo = "info", MessageWarning = "warn", MessageError = "error" }
local function LogType(MessageType)
	if MessageType == nil then
		error("Argument 2 missing or nil", 0)
	end
	for _, Candidate in Enum.MessageType:GetEnumItems() do
		if Candidate == MessageType or Candidate.Name == MessageType or Candidate.Value == MessageType then
			return Candidate
		end
	end
	error(`Unable to cast {R.CastName(MessageType)} to MessageType`, 0)
end
Method("LogService", "Log", Priced(function(Self, MessageType, Message, Context)
	local Item = LogType(MessageType)
	if Item.Name == "MessageError" then
		LogError(Message, Context, 3)
	end
	LogLine(LogKinds[Item.Name], Message, Context, 3)
end))

-- A BindableFunction's callback, as a client runs it: at the bottom of a thread of its own, its outcome handed to Finished as
-- xpcall packs it (lua/bindable.rs run_own: no level above the callback, the thread reused while its runs return, its memory
-- category the setting thread's, an error raised before it first yields logged as an uncaught error is, with its own stack).
-- The caller gets the error as text: a string's own, any other value's empty. Measured in a 0.747 playing client and server:
-- tools/parity/probes/loopback/remote_callback_errors.luau (its BindableFunction rows), engine_threads.luau.
local RunOwn = R.RunOwn
local function Finish(Ok, ...)
	if Ok then
		return ...
	end
	local Err = ...
	error(if type(Err) == "string" then Err else "", 0)
end
local function InvokeFinish(Done, ...)
	if Done then
		return Finish(...)
	end
	return Finish(coroutine.yield())
end
-- BindableFunction:Invoke: the caller waits for its callback to end (when it yielded, resumed two deferred hops after
-- the callback's thread ends via scheduler.rs InvokeHop -> InvokeResume)
R.InvokeOwn = function(Self, Callback, ...)
	return InvokeFinish(RunOwn(Self, Callback, coroutine.running(), ...))
end
local function ApartFinish(Done, ...)
	if not Done then
		error("thread is not yieldable", 0)
	end
	return Finish(...)
end
-- BindableFunction:Invoke from a thread that cannot yield (a metamethod, a sort comparator): the call returns what the
-- callback returns when it ends without yielding, else raises `thread is not yieldable` while the callback goes on (a call with
-- no handler raises it too). Measured in a 0.747 playing client and server: tools/parity/probes/yield_refused.luau.
R.InvokeApart = function(Self, Callback, ...)
	if Self:GetActor() then
		Charge(Cost.ActorInvoke)
	end
	return R.InvokeCopied(ApartFinish(RunOwn(Self, Callback, nil, R.CopiedArguments(...))))
end

-- A method's ContentId argument (a string, as it is): nil raises "Argument 1 missing or nil", anything else "Unable to cast <value>
-- to ContentId", with "double", "bool", "Array" or "Dictionary", "Function" or an item's enum for the value (measured, 0.747, a
-- playing client and a server: GetAssetFetchStatus, GetAssetFetchStatusChangedSignal, TextService:GetFamilyInfoAsync,
-- KeyframeSequenceProvider:GetKeyframeSequenceAsync, AnimationClipProvider:GetAnimationClipAsync and InsertService:CreateMeshPartAsync
-- alike, tools/parity/probes/service_answers.luau)
ContentIdArg = function(Value, Index)
	if Value == nil then
		error(`Argument {Index or 1} missing or nil`, 0)
	elseif type(Value) == "string" then
		return Value
	end
	error(`Unable to cast {R.CastName(Value)} to ContentId`, 0)
end

-- (one signal for each id: R.ContentSignal at the end of this file)
Method("ContentProvider", "GetAssetFetchStatusChangedSignal", function(_, ContentId)
	ContentIdArg(ContentId)
	return R.ContentSignal(ContentId)
end)
-- InsertService:CreateMeshPartAsync "Creates a new MeshPart with specified CollisionFidelity and RenderFidelity" (AssetService's, meshes.rs)
Method("InsertService", "CreateMeshPartAsync", function(_, MeshId, CollisionFidelity, RenderFidelity)
	ContentIdArg(MeshId)
	return game:GetService("AssetService"):CreateMeshPartAsync(Content.fromUri(MeshId), { CollisionFidelity = CollisionFidelity, RenderFidelity = RenderFidelity })
end)


-- Model methods, called above through R, measured in a Studio 0.747 playing client and its server (tools/parity/probes/model_methods.luau).

-- A model's pivot while unset (GetPivotInner, and WorldPivot): the bounding box about its PrimaryPart (weld_model_moves_last.luau), else
-- about the part whose box across the world's axes covers the most ground (its X by Z extent; the first of equal ones), oriented as that part: 26 models of two and three
-- turned parts, one made larger along one axis or another, matched to the bit (no part's own size, volume or face area does).
R.PivotBasis = function(Self) local Primary = if Self:IsA("Model") then RawGet(Self, "PrimaryPart") else nil if Primary then return RawGet(Primary, "CFrame") end
	local Best, Most = nil, -1
	local function Visit(Node)
		if Node:IsA("BasePart") then
			local Frame, Size = RawGet(Node, "CFrame"), RawGet(Node, "Size")
			local _, _, _, R00, R01, R02, _, _, _, R20, R21, R22 = Frame:GetComponents()
			local Ground = (math.abs(R00) * Size.X + math.abs(R01) * Size.Y + math.abs(R02) * Size.Z) * (math.abs(R20) * Size.X + math.abs(R21) * Size.Y + math.abs(R22) * Size.Z)
			if Ground > Most then
				Best, Most = Frame, Ground
			end
		end
		for _, Child in Children(Node) do
			Visit(Child)
		end
	end
	Visit(Self)
	return Best
end

-- Model:MoveTo and Model:move: the pivot's position to Position, every part translated by the same amount (their rotations kept to
-- the bit), raised clear of what can collide (world/lift.rs: a part ends a few float32 steps above what it stands on). A model whose pivot is unset then stores its new box's pivot moved once more
-- (the old pivot plus twice the move, measured: the box moves with the parts, then the move is added), and so does each model in it, after it; a stored pivot moves once;
-- a PrimaryPart's moves with it, and the model's own stays. Of a model that is in the DataModel but in no world only the last half of its parts move, the last first (none of one, one of three), and no pivot (weld_model_moves_stored.luau). Nothing for a model outside the DataModel or with no parts. Priced as PivotTo (not measured). The joints to parts outside it leave the world first, and its WeldConstraints to them are off from then on (weld_writes_shapes.luau, weld_model_moves.luau, weld_model_moves_after.luau). Whether it moved the model.
R.MoveModel = Priced(function(Self, Position, Rejoin)
	local Parts, Others, Models = {}, 0, {}
	for _, Descendant in Self:GetDescendants() do
		if Descendant:IsA("BasePart") then
			table.insert(Parts, Descendant)
		else
			Others += 1
			if Descendant:IsA("Model") then
				table.insert(Models, Descendant)
			end
		end
	end
	if #Parts == 0 then
		Charge(Cost.PivotBase + Others * Cost.PivotDescendant)
		return false
	end
	local World = Self:FindFirstAncestorWhichIsA("WorldRoot") or if Self:IsA("WorldRoot") then Self else nil R.UnjoinToMove(Self) local Delta = Position - GetPivotInner(Self).Position
	local Raised, Heights = R.LiftModel(World or workspace, Self, Parts, Delta, Delta.Y)
	if Raised then
		Delta = Vector3.new(Delta.X, Raised, Delta.Z)
	end
	Together(if Rejoin then "move" else "to", function()
		for At = 1, if World then #Parts else #Parts // 2 do
			local Index = if World then At else #Parts + 1 - At local Part = Parts[Index] local Moved = RawGet(Part, "CFrame") + Delta
			Part.CFrame = if Heights then Moved.Rotation + Vector3.new(Moved.X, Heights[Index], Moved.Z) else Moved
		end
	end)
	R.ReadPlaces(Self)
	Charge(Cost.PivotBase + #Parts * (if Self:IsDescendantOf(workspace) then Cost.PivotPart else Cost.PivotLoose) + Others * Cost.PivotDescendant)
	if not World then return true end
	if not RawGet(Self, "PrimaryPart") then StorePivot(Self, StoredPivot(Self) + Delta) end
	for _, Inner in Models do -- (one with a PrimaryPart keeps its own, as the model does: weld_model_moves_nested.luau)
		if not RawGet(Inner, "PrimaryPart") then StorePivot(Inner, StoredPivot(Inner) + Delta) end
	end
	return true
end)
-- Model:TranslateBy: each part's position by the offset, its rotation kept to the bit; no pivot moves, the model's own neither (Roblox
-- 0.751, a client and a server alike: weld_model_moves_free.luau, weld_model_moves_after.luau). Priced as PivotTo (not measured).
R.TranslateModel = Priced(function(Self, Offset)
	local Moved, Descendants = 0, Self:GetDescendants()
	Together("each", function()
		for _, Part in Descendants do if Part:IsA("BasePart") then Moved += 1 Part.CFrame = RawGet(Part, "CFrame") + Offset end end
	end)
	R.ReadPlaces(Self) Charge(Cost.PivotBase + Moved * (if Self:IsDescendantOf(workspace) then Cost.PivotPart else Cost.PivotLoose) + (#Descendants - Moved) * Cost.PivotDescendant)
end)
Method("Model", "move", function(Self, Position) -- (MoveTo, then its parts are joined to those outside it that they touch: weld_model_moves_free.luau)
	if Self:IsDescendantOf(game) and R.MoveModel(Self, Position, true) then R.JoinMoved(Self) end
end)
-- The old box methods: GetModelCFrame is GetBoundingBox's CFrame, GetModelSize its size (an empty model's the identity and zero)
Method("Model", "GetModelCFrame", Priced(function(Self)
	Charge(Cost.ModelQuery)
	return (GetBoundingBoxInner(Self))
end))
Method("Model", "GetModelSize", Priced(function(Self)
	Charge(Cost.ModelExtentsQuery)
	local _, Size = GetBoundingBoxInner(Self)
	return Size
end))
-- Model:PivotTo puts each part at Target * Pivot:ToObjectSpace(it), the primary part too (so a model's pivot after it carries the
-- float steps of that product), and keeps each part's offset from the pivot: a later PivotTo, while the pivot is the one the last
-- left and the part is where it put it, uses the kept offset, so PivotTo to the same target again changes nothing (measured to the
-- bit, 0.747: models with and without a PrimaryPart, a PivotOffset, three targets, each twice; a Part's PivotTo composes as before).
local PivotOffsets = setmetatable({}, { __mode = "k" })
local PivotsLeft = setmetatable({}, { __mode = "k" })
R.PivotBegin = function(Self, Pivot)
	local First = PivotOffsets[Self] == nil
	if PivotsLeft[Self] ~= Pivot then
		PivotOffsets[Self] = setmetatable({}, { __mode = "k" })
	end
	PivotsLeft[Self] = nil return First -- offsets are forgotten if the last call left another pivot
end
R.PivotPlace = function(Self, Item, Target, Pivot, Current)
	local Kept = PivotOffsets[Self]
	local Entry = Kept[Item]
	local Offset = if Entry and Entry.At == Current then Entry.Offset else Pivot:ToObjectSpace(Current)
	Kept[Item] = { Offset = Offset, Placed = true }
	return Target * Offset
end
-- (once the call's parts are written and settled: where each part is now, as stored, and the pivot the call leaves, the target or
-- with a PrimaryPart its pivot where the call put it; a target written orthonormalized keeps its offset: cframe_writes.luau)
R.PivotDone = function(Self, Target)
	for Item, Entry in PivotOffsets[Self] or {} do
		if Entry.Placed then
			Entry.At = if Item:IsA("BasePart") then RawGet(Item, "CFrame") else GetPivotInner(Item)
			Entry.Placed = nil
		end
	end
	PivotsLeft[Self] = if Self:IsA("Model") and RawGet(Self, "PrimaryPart") then GetPivotInner(Self) else Target
end
-- SetIdentityOrientation and ResetOrientationToIdentity change nothing a script sees (a model turned between them stays turned)
for _, Name in { "SetIdentityOrientation", "ResetOrientationToIdentity" } do
	Method("Model", Name, function() end)
end

-- A method argument as a client's methods cast it (measured in a 0.747 playing client and a server: tools/parity/probes/
-- arg_checks.luau, humanoid_description_emotes.luau, primary_part_cframe.luau): the arguments are cast from the last to the
-- first, and a value that is no argument's type raises "Unable to cast <value> to <type>", the value named "double", "bool",
-- "Array" (a table with an array part, or empty) or "Dictionary", "Function", an item's enum, "null" for a userdata of no type,
-- else its type; nil, where the argument has no default, "Argument <n> missing or nil". An Object takes nil and any Instance
-- ("Unable to cast value to Object" for anything else); a string takes a number as its text (StringParam).
local CastName = R.CastName -- (lua/arguments.rs cast_name, the one naming of a value in a cast error)
local Cast = {}
function Cast.Object(Value)
	if Value ~= nil and typeof(Value) ~= "Instance" and typeof(Value) ~= "Object" then
		error("Unable to cast value to Object", 0)
	end
	return Value
end
function Cast.string(Value, Index, Default)
	if Value == nil and Default ~= nil then
		return Default
	end
	return StringParam.Read(Value, Index)
end
-- (as a client casts them, tools/parity/expected/argument_checks.txt: a number, a boolean as 1 or 0, a text that starts with a number
-- for a float or a double, that is one for an int and that is a whole decimal one for an int64; int and int64 round half away from
-- zero: AddEmote's 1.5 is 2, 2.5 is 3)
local function Number(Value, Index, Default, Type)
	if Value == nil then
		if Default ~= nil then
			return Default
		end
		error(`Argument {Index} missing or nil`, 0)
	end
	local Read = if type(Value) == "number" then Value
		elseif type(Value) == "boolean" then (if Value then 1 else 0)
		elseif type(Value) == "string" then R.NumberText(Value, Type)
		else nil
	if Read == nil then
		error(`Unable to cast {CastName(Value)} to {Type}`, 0)
	end
	if Type == "int" or Type == "int64" then
		Read = if Read < 0 then -math.floor(-Read + 0.5) else math.floor(Read + 0.5)
	end
	return Read
end
for _, Type in { "double", "float", "int", "int64" } do
	Cast[Type] = function(Value, Index, Default)
		return Number(Value, Index, Default, Type)
	end
end
-- (a table without an array part; its keys strings or numbers, else "Invalid table key type used", as TweenService:Create's goals)
function Cast.Dictionary(Value, Index, Default)
	if Value == nil then
		if Default ~= nil then
			return Default
		end
		error(`Argument {Index} missing or nil`, 0)
	elseif type(Value) ~= "table" or rawlen(Value) > 0 then
		error(`Unable to cast {CastName(Value)} to Dictionary`, 0)
	end
	for Key in Value do
		if type(Key) ~= "string" and type(Key) ~= "number" then
			error("Invalid table key type used", 0)
		end
	end
	return Value
end
function Cast.Array(Value, Index)
	if Value == nil then
		error(`Argument {Index} missing or nil`, 0)
	elseif type(Value) ~= "table" or (rawlen(Value) == 0 and next(Value) ~= nil) then
		error(`Unable to cast {CastName(Value)} to Array`, 0)
	end
	return Value
end
-- (an item of the enum, an item's name, or a number cut toward zero to an item's value: lua/convert.rs coerce_enum_arg)
local function CastEnum(EnumName, Value, Index, Default)
	if Value == nil then
		if Default ~= nil then
			return Default
		end
		error(`Argument {Index} missing or nil`, 0)
	end
	local Type = Enum[EnumName]
	local Kind = typeof(Value)
	if Kind == "EnumItem" and Value.EnumType == Type then
		return Value
	end
	for _, Item in Type:GetEnumItems() do
		if (Kind == "string" and Item.Name == Value) or (Kind == "number" and Value == Value and math.abs(Value) ~= math.huge and Item.Value == (if Value < 0 then math.ceil(Value) else math.floor(Value))) then
			return Item
		end
	end
	error(`Unable to cast {CastName(Value)} to {EnumName}`, 0)
end
-- A method's arguments by their types (`{ Type, Default }`, an enum's name for its items), cast from the last to the first
local function CastAll(Types, ...)
	local Values = table.pack(...)
	for Index = #Types, 1, -1 do
		local Type, Default = Types[Index][1], Types[Index][2]
		local Caster = Cast[Type]
		if Caster then
			Values[Index] = Caster(Values[Index], Index, Default)
		else
			Values[Index] = CastEnum(Type, Values[Index], Index, Default)
		end
	end
	return table.unpack(Values, 1, #Types)
end

-- Model:GetPrimaryPartCFrame and SetPrimaryPartCFrame (measured in a 0.747 playing client and a server:
-- tools/parity/probes/primary_part_cframe.luau): the CFrame is cast first ("Argument 1 missing or nil", "Unable to cast string to
-- CoordinateFrame"), then a model whose PrimaryPart is unset, or no longer under the model (taken out or destroyed), raises
-- "Model:SetPrimaryPartCFrame() failed because no PrimaryPart has been set, or the PrimaryPart no longer exists. Please set
-- Model.PrimaryPart before using this." (GetPrimaryPartCFrame's names itself). They read and set the primary part's own CFrame,
-- not the model's pivot: its PivotOffset and the model's WorldPivot play no part. The model's other parts, then that one, are moved by the
-- step to there and turned about it, to the bit (weld_model_moves_nested.luau), each said as TranslateBy's (weld_model_moves.luau; priced as PivotTo's move).
PrimaryPartCFrame = Priced(function(Self, Count, Target)
	local Name = if Count then "SetPrimaryPartCFrame" else "GetPrimaryPartCFrame"
	if Count then
		if Target == nil then
			error("Argument 1 missing or nil", 0)
		elseif typeof(Target) ~= "CFrame" then
			error(`Unable to cast {CastName(Target)} to CoordinateFrame`, 0)
		end
	end
	local Primary = RawGet(Self, "PrimaryPart")
	if not Primary or not Primary:IsDescendantOf(Self) then
		error(`Model:{Name}() failed because no PrimaryPart has been set, or the PrimaryPart no longer exists. Please set Model.PrimaryPart before using this.`, 0)
	end
	if not Count then
		Charge(Cost.ModelQuery)
		return Primary.CFrame
	end
	if Primary.CFrame == Target then Charge(Cost.PivotBase) return nil end -- (nothing moves, says anything or gets a pivot of its own: weld_model_moves_after.luau)
	local From, To = Primary.CFrame, Target.Position; local Step, Turn = To - From.Position, Target.Rotation * From.Rotation:Inverse()
	local function Placed(At) return Turn * (At + Step - To) + To end
	local Moved, Others, Kept = 0, 0, 0 -- (the PrimaryPart among the Others, at a part's price below)
	Together("each", function()
		Moved, Others, Kept = MoveDescendants(Self, Placed, StoredPivot, true, Primary) Primary.CFrame = Placed(From)
	end)
	Charge(Cost.PivotBase + (Moved + 1) * (if Self:IsDescendantOf(workspace) then Cost.PivotPart else Cost.PivotLoose) + Kept * Cost.PivotKept + (Others - 1) * Cost.PivotDescendant)
	StorePivot(Self, GetPivotInner(Self)) -- (its PrimaryPart's, where that stands now: one below its assembly's root was not moved, loopback/weld_model_moves_told.luau)
	return nil
end)

-- HumanoidDescription's emotes (measured in a 0.747 playing client and a server: tools/parity/probes/humanoid_description_emotes.luau),
-- kept in its EmotesDataInternal and EquippedEmotesDataInternal (which a clone copies and a script cannot read) as JSON:
-- - The emotes are a dictionary of names, each a list of asset ids: ids are numbers (other values are dropped, a name left with
--   none is dropped), rounded half away from zero, each once, in ascending order; a number for a name is its text. GetEmotes gives
--   a new copy each call. SetEmotes replaces them (a table with an array part "Unable to cast Array to Dictionary"); AddEmote adds
--   an id to a name's list; RemoveEmote takes a name out (one it lacks changes nothing). Each fires EmotesChanged with a copy,
--   SetEmotes and AddEmote even when nothing changed, RemoveEmote only when it took one out.
-- - The equipped emotes are a list of { Slot, Name } in slot order: SetEquippedEmotes takes a list (a dictionary "Unable to cast
--   Dictionary to Array") of names, which take the slots 1, 2, ... in the order they come, and { Slot = <number>, Name = <string> }
--   tables (the slot rounded; any number), the later of two for one slot kept; other entries are dropped, and no slot is checked
--   against the emotes. It fires EquippedEmotesChanged with a copy every time.
local function EmoteData(Self, Property)
	local Text = RawGet(Self, Property)
	if type(Text) == "string" and Text ~= "" then
		local Ok, Data = R.JsonDecode(Text)
		if Ok and type(Data) == "table" then
			return Data
		end
	end
	return {}
end
local function Round(Value)
	return if Value < 0 then -math.floor(-Value + 0.5) else math.floor(Value + 0.5)
end
local function EmotesCopy(Emotes)
	local Copy = {}
	for Name, Ids in Emotes do
		Copy[Name] = table.clone(Ids)
	end
	return Copy
end
local function SetEmoteData(Self, Emotes)
	local Kept = {}
	for Name, Ids in Emotes do
		if #Ids > 0 then
			Kept[Name] = Ids
		end
	end
	RawSet(Self, "EmotesDataInternal", R.JsonEncode(Kept), true)
	R.FireEvent(Self, "EmotesChanged", EmotesCopy(Kept))
end
local function EmoteIds(List)
	local Seen, Ids = {}, {}
	if type(List) == "table" then
		for Index = 1, rawlen(List) do
			local Id = rawget(List, Index)
			if type(Id) == "number" and Id == Id then
				Id = Round(Id)
				if not Seen[Id] then
					Seen[Id] = true
					table.insert(Ids, Id)
				end
			end
		end
	end
	table.sort(Ids)
	return Ids
end
Method("HumanoidDescription", "GetEmotes", function(Self)
	return EmotesCopy(EmoteData(Self, "EmotesDataInternal"))
end)
Method("HumanoidDescription", "SetEmotes", function(Self, ...)
	local Emotes = CastAll({ { "Dictionary" } }, ...)
	local Kept = {}
	for Name, Ids in Emotes do
		Kept[tostring(Name)] = EmoteIds(Ids)
	end
	SetEmoteData(Self, Kept)
end)
Method("HumanoidDescription", "AddEmote", function(Self, ...)
	local Name, Id = CastAll({ { "string" }, { "int64" } }, ...)
	local Emotes = EmoteData(Self, "EmotesDataInternal")
	local Ids = Emotes[Name] or {}
	table.insert(Ids, Id)
	Emotes[Name] = EmoteIds(Ids)
	SetEmoteData(Self, Emotes)
end)
Method("HumanoidDescription", "RemoveEmote", function(Self, ...)
	local Name = CastAll({ { "string" } }, ...)
	local Emotes = EmoteData(Self, "EmotesDataInternal")
	if Emotes[Name] ~= nil then
		Emotes[Name] = nil
		SetEmoteData(Self, Emotes)
	end
end)
local function EquippedList(Self)
	local List = {}
	for _, Entry in EmoteData(Self, "EquippedEmotesDataInternal") do
		table.insert(List, { Slot = Entry[1], Name = Entry[2] })
	end
	return List
end
Method("HumanoidDescription", "GetEquippedEmotes", function(Self)
	return EquippedList(Self)
end)
Method("HumanoidDescription", "SetEquippedEmotes", function(Self, ...)
	local Given = CastAll({ { "Array" } }, ...)
	local Slots, Next = {}, 0
	for Index = 1, rawlen(Given) do
		local Entry = rawget(Given, Index)
		if type(Entry) == "string" then
			Next += 1
			Slots[Next] = Entry
		elseif type(Entry) == "table" and type(rawget(Entry, "Slot")) == "number" and type(rawget(Entry, "Name")) == "string" then
			Slots[Round(rawget(Entry, "Slot"))] = rawget(Entry, "Name")
		end
	end
	local Order = {}
	for Slot in Slots do
		table.insert(Order, Slot)
	end
	table.sort(Order)
	local Stored = {}
	for _, Slot in Order do
		table.insert(Stored, { Slot, Slots[Slot] })
	end
	RawSet(Self, "EquippedEmotesDataInternal", R.JsonEncode(Stored), true)
	R.FireEvent(Self, "EquippedEmotesChanged", EquippedList(Self))
end)

-- RemoteFunction:InvokeClient in a client's run (a loopback run's is loopback.luau's, a server's server.luau's): the arguments are
-- converted first (R.Sendable), then the player checked ("Argument 1 missing or nil", "Argument 1 is invalid: expected 'Player'
-- instance type"), then a remote in the DataModel raises "InvokeClient can only be called from the server", then a thread that cannot
-- yield "thread is not yieldable"; a parentless one waits for good (a 0.747 playing client: tools/parity/probes/remote_call_order.luau)
Method("RemoteFunction", "InvokeClient", function(Self, Player, ...)
	R.Sendable(select("#", ...) + 2, ...) if Player == nil then
		error("Argument 1 missing or nil", 0)
	elseif R.ObjectCast(Player) or typeof(Player) ~= "Instance" or not Player:IsA("Player") then -- (a value no Instance: "Unable to cast value to Object", argument_checks_emulated.luau)
		error("Argument 1 is invalid: expected 'Player' instance type", 0)
	elseif Self.Parent then
		error("InvokeClient can only be called from the server", 0)
	end
	if not coroutine.isyieldable() then error("thread is not yieldable", 0) end return coroutine.yield()
end)

-- AnalyticsService's Log methods: their arguments cast by their API types from the last to the first (measured in a 0.747
-- playing client and a server: tools/parity/probes/arg_checks.luau), then, as a Studio play test's sides answer (0.751:
-- tools/parity/probes/studio_web_answers.luau, loopback/studio_web_answers_server.luau), an error line and no error: on a client
-- "AnalyticsService can only be executed on the game server."; on a server the first field that breaks a rule ("AnalyticsService:
-- instance must be a Player object." for no Player, then the method's own fields), else the info line "AnalyticsService: <method>
-- event fired.". The limits on how many currencies or funnels an experience has are not checked there (6 and 11 all fired).
local AnalyticsTypes = {
	LogCustomEvent = { { "Object" }, { "string" }, { "double", 1 }, { "Dictionary", {} } },
	LogEconomyEvent = { { "Object" }, { "AnalyticsEconomyFlowType" }, { "string" }, { "float" }, { "float" }, { "string" }, { "string", "" }, { "Dictionary", {} } },
	LogFunnelStepEvent = { { "Object" }, { "string" }, { "string", "" }, { "int", 1 }, { "string", "" }, { "Dictionary", {} } },
	LogJourneyEvent = { { "Object" }, { "string" }, { "string" }, { "string", "" }, { "Dictionary", {} } },
	LogOnboardingFunnelStepEvent = { { "Object" }, { "int" }, { "string", "" }, { "Dictionary", {} } },
	LogProgressionCompleteEvent = { { "Object" }, { "string" }, { "int" }, { "string", "" }, { "Dictionary", {} } },
	LogProgressionEvent = { { "Object" }, { "string" }, { "AnalyticsProgressionType" }, { "int" }, { "string", "" }, { "Dictionary", {} } },
	LogProgressionFailEvent = { { "Object" }, { "string" }, { "int" }, { "string", "" }, { "Dictionary", {} } },
	LogProgressionStartEvent = { { "Object" }, { "string" }, { "int" }, { "string", "" }, { "Dictionary", {} } },
}
local function AnalyticsField(Field, Why)
	return `AnalyticsService: Event field {Field} is invalid. {Why}`
end
-- What is wrong with a text field, or nil: every method's texts alike (Studio 0.752: tools/parity/probes/studio_analytics_fields.luau).
-- Its length is in bytes; `MayBeEmpty`: a field left out reads "" and is no problem. The characters are listed as the line lists them,
-- so a newline ends its first line.
local function AnalyticsText(Field, Value, MayBeEmpty)
	if Value == "" and not MayBeEmpty then
		return AnalyticsField(Field, "Because the field is empty.")
	elseif #Value > 50 then
		return AnalyticsField(Field, "Because the field is greater than 50 characters.")
	elseif string.find(Value, "[,\"'\r\n]") then
		return AnalyticsField(Field, "Because the field contains one of these characters: , \" ' \r \n ")
	end
	return nil
end
local function AnalyticsStep(Step)
	if Step < 1 or Step > 100 then
		return AnalyticsField("step", "Step must be between 1 and 100.")
	end
	return nil
end
-- each method's own fields, by its arguments after the player: the first problem's line, or nil (which of two bad fields is named was
-- measured for the progression methods only: the level before the path)
local AnalyticsRules = {
	LogCustomEvent = function(Name)
		return AnalyticsText("eventName", Name)
	end,
	LogEconomyEvent = function(_, Currency, Amount, _, Transaction, Sku)
		return AnalyticsText("currencyType", Currency) or (if Amount < 0 then AnalyticsField("amount < 0", "") else nil)
			or AnalyticsText("transactionType", Transaction) or AnalyticsText("itemSku", Sku, true)
	end,
	LogFunnelStepEvent = function(Funnel, Session, Step, StepName)
		return AnalyticsText("funnelName", Funnel) or AnalyticsText("funnelSessionId", Session, true) or AnalyticsStep(Step) or AnalyticsText("stepName", StepName, true)
	end,
	LogOnboardingFunnelStepEvent = function(Step, StepName)
		return AnalyticsStep(Step) or AnalyticsText("stepName", StepName, true)
	end,
	LogJourneyEvent = function(Journey, Node)
		return AnalyticsText("journeyName", Journey) or AnalyticsText("nodeName", Node)
			or (if string.sub(Node, 1, 2) == "__" then AnalyticsField("nodeName", "Because the field starts with '__', which is reserved.") else nil)
	end,
	LogProgressionEvent = function(Path, _, _, Level)
		return AnalyticsText("levelName", Level) or AnalyticsText("progressionPathName", Path)
	end,
	LogProgressionStartEvent = function(Path, _, Level)
		return AnalyticsText("levelName", Level) or AnalyticsText("progressionPathName", Path)
	end,
}
AnalyticsRules.LogProgressionCompleteEvent = AnalyticsRules.LogProgressionStartEvent
AnalyticsRules.LogProgressionFailEvent = AnalyticsRules.LogProgressionStartEvent
for Name, Types in AnalyticsTypes do
	Method("AnalyticsService", Name, function(_, ...)
		local Arguments = table.pack(CastAll(Types, ...))
		if not game:GetService("RunService"):IsServer() then
			R.LogLine("error", "AnalyticsService can only be executed on the game server.", nil)
			return
		end
		local Player = Arguments[1]
		local Problem
		if typeof(Player) ~= "Instance" or not Player:IsA("Player") then
			Problem = "AnalyticsService: instance must be a Player object."
		elseif AnalyticsRules[Name] then
			Problem = AnalyticsRules[Name](table.unpack(Arguments, 2, Arguments.n))
		end
		if Problem then
			R.LogLine("error", Problem, nil)
		else
			R.LogLine("info", `AnalyticsService: {Name} event fired.`, nil)
		end
	end)
end

-- Chat:Chat(partOrCharacter, message, color) (measured likewise): its casts (a color is a ChatColor, Blue when left off), then
-- "partOrCharacter must be non-nil", "partOrCharacter must be in the Workspace", "message must be non-empty". The bubble it
-- shows is a client's GUI, not drawn here; Chat.Chatted fires with the three ("Fires when Chat:Chat() is called": its reference).
Method("Chat", "Chat", function(Self, ...)
	local Part, Message, Color = CastAll({ { "Object" }, { "string" }, { "ChatColor", Enum.ChatColor.Blue } }, ...)
	if Part == nil then
		error("partOrCharacter must be non-nil", 0)
	elseif not Part:IsDescendantOf(workspace) then
		error("partOrCharacter must be in the Workspace", 0)
	elseif Message == "" then
		error("message must be non-empty", 0)
	end
	R.FireEvent(Self, "Chatted", Part, Message, Color) Missing("Chat", "Chat (the bubble is not drawn)")
end)

-- MarketplaceService:PromptSubscriptionPurchase(user, subscriptionId) (measured likewise): its casts, then "First argument to
-- PromptSubscriptionPurchase must be a player" for anything that is no Player, "Invalid SubscriptionId" for an id that does not
-- start "EXP-" ("EXP-1" was taken, "5" and a table's text refused; the order of the two checks was not measured). The prompt is
-- a client's GUI, not emulated.
Method("MarketplaceService", "PromptSubscriptionPurchase", function(_, ...)
	local User, Id = CastAll({ { "Object" }, { "string" } }, ...)
	if User == nil or not User:IsA("Player") then
		error("First argument to PromptSubscriptionPurchase must be a player", 0)
	elseif string.sub(Id, 1, 4) ~= "EXP-" then
		error("Invalid SubscriptionId", 0)
	end
	Missing("MarketplaceService", "PromptSubscriptionPurchase")
end)

-- KeyframeSequenceProvider's and AnimationClipProvider's GetAnimationsAsync(userId) and the deprecated GetAnimations (measured,
-- a 0.747 playing client and server: tools/parity/probes/animation_members.luau): the id is cast as a "User" (UserArg), then a
-- thread that cannot yield gets "thread is not yieldable", then the web answers "HTTP 403" after a wait (WebAnswerWait: the time the
-- requests took there). AnimationClipProvider:GetClipEvaluatorAsync casts its ContentId and raises
-- "AnimationClipProvider:GetClipEvaluatorAsync is not currently enabled" at once, also where the thread cannot yield.
-- AnimationClipProvider's refuses a user id below 1 before any request, both names with one text (Studio 0.751, a play test's client
-- and server: tools/parity/probes/studio_anim_errors.luau).
local WebAnswerWait = 0.2
-- A "User" argument: the user id it is taken for (lua/users.rs argument)
local function UserArg(Value)
	local Id, Problem = R.UserArgument(Value, 1)
	if not Id then
		error(Problem, 0)
	end
	return Id
end
for _, Provider in { "KeyframeSequenceProvider", "AnimationClipProvider" } do
	for _, Name in { "GetAnimationsAsync", "GetAnimations" } do
		Method(Provider, Name, function(_, UserId)
			local Id = UserArg(UserId)
			-- (KeyframeSequenceProvider's, a Studio play test's sides alike at once, 0.751: studio_web_answers)
			if Provider == "KeyframeSequenceProvider" and Id <= 0 then
				error("KeyframeSequenceProvider:GetAnimations userId is not a positive number!", 0)
			end
			if not coroutine.isyieldable() then
				error("thread is not yieldable", 0)
			end
			if Provider == "AnimationClipProvider" and Id < 1 then
				error("AnimationClipProvider:GetAnimations userId is not a positive number!", 0)
			end
			task.wait(WebAnswerWait)
			error("HTTP 403", 0)
		end)
	end
end
Method("AnimationClipProvider", "GetClipEvaluatorAsync", function(_, AssetId)
	ContentIdArg(AssetId)
	error("AnimationClipProvider:GetClipEvaluatorAsync is not currently enabled", 0)
end)

-- Engine data methods (parity package U, measured in a 0.747 playing client and a server, each probe twice:
-- tools/parity/probes/engine_data_methods.luau). The casts are a client's, from the last argument to the first (CastAll).
function Cast.bool(Value, Index, Default)
	if Value == nil then
		if Default ~= nil then
			return Default
		end
		error(`Argument {Index} missing or nil`, 0)
	elseif type(Value) == "number" then
		return Value ~= 0
	elseif type(Value) == "string" and (string.lower(Value) == "true" or string.lower(Value) == "false") then
		return string.lower(Value) == "true"
	elseif type(Value) ~= "boolean" then
		error(`Unable to cast {CastName(Value)} to bool`, 0)
	end
	return Value
end
function Cast.Function(Value, Index)
	if Value == nil then
		error(`Argument {Index} missing or nil`, 0)
	elseif type(Value) ~= "function" then
		error(`Unable to cast {CastName(Value)} to Function`, 0)
	end
	return Value
end
function Cast.Vector3(Value, Index)
	if Value == nil then
		error(`Argument {Index} missing or nil`, 0)
	elseif typeof(Value) ~= "Vector3" then
		error(`Unable to cast {CastName(Value)} to Vector3`, 0)
	end
	return Value
end
-- (an Object a method needs: nil is "Argument n missing or nil")
function Cast.Instance(Value, Index)
	if Value == nil then
		error(`Argument {Index} missing or nil`, 0)
	end
	return Cast.Object(Value)
end
local function OnServer()
	return not game:GetService("RunService"):IsClient()
end

-- ContentProvider's encryption keys and encrypted assets: taken and forgotten (ListEncryptedAssets lists none, even after a
-- register); ids are ContentIds, keys strings. Preload (deprecated) fetches nothing here.
Method("ContentProvider", "ListEncryptedAssets", function()
	return {}
end)
for _, Name in { "RegisterDefaultEncryptionKey", "RegisterDefaultSessionKey" } do
	Method("ContentProvider", Name, function(_, ...)
		CastAll({ { "string" } }, ...)
	end)
end
Method("ContentProvider", "UnregisterDefaultEncryptionKey", function() end)
Method("ContentProvider", "UnregisterEncryptedAsset", function(_, Id)
	ContentIdArg(Id)
end)
Method("ContentProvider", "Preload", function(_, Id)
	ContentIdArg(Id)
end)
-- (an id that names no asset is taken without an error, the page's "throws an error if assetId isn't a valid asset ID"
-- aside: Studio 0.751, the docs_content_provider probe; the session variant registers "exactly as" this one does)
for _, Name in { "RegisterEncryptedAsset", "RegisterSessionEncryptedAsset" } do
	Method("ContentProvider", Name, function(_, Id, Key)
		Cast.string(Key, 2)
		ContentIdArg(Id)
	end)
end
-- GetAssetFetchStatusChangedSignal: one signal for each id, named "<id>AssetFetchStatusChanged" with rbxassetid:// left off
-- (an rbxthumb:// id gains "&filters=" as a client writes it); an http(s) URL is no content id.
-- The request owns its signal (services/content_provider.rs). The status argument is documented at
-- https://create.roblox.com/docs/reference/engine/classes/ContentProvider#GetAssetFetchStatusChangedSignal
R.ContentSignal = function(Id)
	local Key = Id
	if string.find(Key, "^rbxassetid://") then
		Key = string.sub(Key, #"rbxassetid://" + 1)
	end

	if string.find(Id, "^https?://") then
		error(`ContentProvider:GetAssetFetchStatusChangedSignal: {Id} is not a valid content id`, 0)
	elseif string.find(Key, "^rbxthumb://") and not string.find(Key, "filters=", 1, true) then
		Key ..= "&filters="
	end

	return R.FetchStatusSignal(Key)
end

-- CollectionService: GetCollection (deprecated for GetTagged) answers an empty list, and GetCollections an instance's
-- collections, the CreateCollection handles it is a member of (R.CollectionHandles: this file's end block).
Method("CollectionService", "GetCollection", function(_, ...)
	CastAll({ { "string" } }, ...)
	return {}
end)
Method("CollectionService", "GetCollections", function(_, ...)
	-- (cast as a client casts it, nil itself taken: lua/arguments.rs CHECKED_EMULATED)
	return R.CollectionHandles((...))
end)

-- LogService: ClearOutput empties the history (R.LogClear); GetLogHistoryAsync asks the web for a user's log (after its
-- casts it reports itself), and a playing client, which is in no Team Test ("only available from a participant's client during
-- a Team Test", LogService.yaml), raises RemoteLogsUnavailable (a Studio 0.751 play test's client:
-- tools/parity/probes/studio_script_services_client.luau); GetLogger: below.
Method("LogService", "ClearOutput", function() R.LogClear() end)
Method("LogService", "GetLogHistoryAsync", function(_, User)
	UserArg(User)
	local Run = game:GetService("RunService")
	if Run:IsClient() and not Run:IsServer() then
		error("RemoteLogsUnavailable", 0)
	end
	Missing("LogService", "GetLogHistoryAsync")
	return {}
end)
-- GetLogger(name), LogService's and a Logger's: one Logger for each name under its parent (LogService, or the logger), typeof
-- "Object", tostring "Logger". Measured on a 0.747 playing client and a server (tools/parity/probes/logger_members.luau):
-- - a name is a string or a number's text: "" raises "Logger name cannot be empty", one with a "." "Logger name cannot contain
--   '.'" (LogService's "a.b" too); a logger's FullPath is its parent logger's, a ".", its Name;
-- - its members are Logger's and Object's: Name, FullPath, ClassName ("Logger"), Output, Info, Warn, Error, Log, GetLogger,
--   MessageOut, IsA, GetPropertyChangedSignal and Changed, each also by its name with a lower-case first letter; another key
--   raises "<key> is not a valid member of Logger"; a write to a property "Unable to assign property <name>. Property is read
--   only", to anything else that first error;
-- - Output, Info, Warn, Error and Log(messageType, message, context) log a line as LogService's do, but Error raises nothing; the
--   line (its text, its MessageType and a copy of the context, an empty table without one) fires the logger's MessageOut and each
--   of its parent loggers';
-- - IsA(name) is true for "Logger" and "Object" (false for a name that is no string); GetPropertyChangedSignal(property) is a new
--   value each call of the property's "<property>Changed" signal, which never fires, else "<name> is not a valid property name.";
--   both raise "Argument 1 missing or nil" without an argument;
-- - a method called with '.', or on anything but a logger, raises "Expected ':' not '.' calling member function <name>".
local LoggerOf = setmetatable({}, { __mode = "k" }) -- (a logger's state: Name, FullPath, Parent, Children and its signals)
local LoggerRoots = {} -- (LogService's loggers by name)
local LoggerProperties = { Name = true, FullPath = true, ClassName = true }
local LoggerLevels = { Output = "print", Info = "info", Warn = "warn", Error = "error" }
local LoggerTypes = { print = "MessageOutput", info = "MessageInfo", warn = "MessageWarning", error = "MessageError" }
local LoggerMethods = {}
local NewLogger
local function LoggerSelf(Self, Member)
	local State = LoggerOf[Self]
	if not State then
		error(`Expected ':' not '.' calling member function {Member}`, 0)
	end
	return State
end
local function LoggerName(Name)
	Name = tostring(Name)
	if Name == "" then
		error("Logger name cannot be empty", 0)
	elseif string.find(Name, ".", 1, true) then
		error("Logger name cannot contain '.'", 0)
	elseif string.find(Name, "%c") then -- (documented: "raises an error if the name ... contains control characters"; its words are ours)
		error("Logger name cannot contain control characters", 0)
	end
	return Name
end
-- (one line: logged as LogService's are, then the logger's MessageOut and its parents')
local function LoggerLine(State, Kind, Message, Given, Position)
	local Text, _, Context = LogLine(Kind, Message, Given, Position)
	local Type = Enum.MessageType[LoggerTypes[Kind]]
	while State do
		R.FireSignal(State.MessageOut, Text, Type, if Context then LogContext(Context) else {})
		State = State.Parent
	end
end
for Member, Kind in LoggerLevels do
	LoggerMethods[Member] = function(Self, Message, Context)
		LoggerLine(LoggerSelf(Self, Member), Kind, Message, Context, 2)
	end
end
function LoggerMethods.Log(Self, MessageType, Message, Context)
	local State = LoggerSelf(Self, "Log")
	local Item = LogType(MessageType)
	LoggerLine(State, LogKinds[Item.Name], Message, Context, 3)
end
function LoggerMethods.GetLogger(Self, ...)
	local State = LoggerSelf(Self, "GetLogger")
	local Name = ...
	if type(Name) ~= "string" and type(Name) ~= "number" then
		error(if select("#", ...) == 0 then "missing argument #2 (string expected)" else `invalid argument #2 (string expected, got {typeof(Name)})`, 2)
	end
	Name = LoggerName(Name)
	return State.Children[Name] or NewLogger(Name, State)
end
function LoggerMethods.IsA(Self, ...)
	LoggerSelf(Self, "IsA")
	local Class = ...
	if Class == nil then
		error("Argument 1 missing or nil", 0)
	end
	return Class == "Logger" or Class == "Object"
end
function LoggerMethods.GetPropertyChangedSignal(Self, ...)
	local State = LoggerSelf(Self, "GetPropertyChangedSignal")
	local Property = ...
	if Property == nil then
		error("Argument 1 missing or nil", 0)
	elseif not LoggerProperties[Property] then
		error(`{Property} is not a valid property name.`, 0)
	end
	local Signal = State.Signals[Property]
	if not Signal then
		Signal = R.NewSignal(Property .. "Changed")
		State.Signals[Property] = Signal
	end
	return R.SignalCopy(Signal)
end
local function LoggerMember(State, Key)
	if type(Key) ~= "string" then
		return nil
	elseif LoggerProperties[Key] then
		return if Key == "ClassName" then "Logger" else State[Key]
	elseif Key == "MessageOut" then
		return State.MessageOut
	elseif Key == "Changed" then
		State.Changed = State.Changed or R.NewSignal("Changed")
		return State.Changed
	end
	return LoggerMethods[Key]
end
local LoggerMeta = {
	__index = function(Self, Key)
		local State = LoggerOf[Self]
		local Value = LoggerMember(State, Key)
		if Value == nil and type(Key) == "string" then
			Value = LoggerMember(State, string.upper(string.sub(Key, 1, 1)) .. string.sub(Key, 2))
		end
		if Value == nil then
			error(`{Key} is not a valid member of Logger`, 0)
		end
		return Value
	end,
	__newindex = function(_, Key)
		error(if LoggerProperties[Key] then `Unable to assign property {Key}. Property is read only` else `{Key} is not a valid member of Logger`, 0)
	end,
	__tostring = function()
		return "Logger"
	end,
	__metatable = "The metatable is locked",
}
function NewLogger(Name, Parent)
	local Logger = newproxy(true)
	local Meta = getmetatable(Logger)
	for Key, Value in LoggerMeta do
		Meta[Key] = Value
	end
	local State = {
		Name = Name,
		FullPath = if Parent then `{Parent.FullPath}.{Name}` else Name,
		Parent = Parent,
		Children = {},
		Signals = {},
		MessageOut = R.NewSignal("MessageOut"),
	}
	LoggerOf[Logger] = State
	R.Register(Logger, "Object")
	if Parent then
		Parent.Children[Name] = Logger
	else
		LoggerRoots[Name] = Logger
	end
	return Logger
end
Method("LogService", "GetLogger", function(_, ...)
	local Name = ... if type(Name) ~= "string" and type(Name) ~= "number" then -- (nil itself is "invalid argument", measured: argument_checks_emulated.luau)
		if select("#", ...) == 0 then ArgumentError("GetLogger", "missing argument #2", "string expected") end
		ArgumentError("GetLogger", "invalid argument #2", `string expected, got {typeof(Name)}`)
	end
	Name = LoggerName(Name)
	return LoggerRoots[Name] or NewLogger(Name, nil)
end)

-- Stats: every developer memory tag reads 0 on a playing client and a server; the total is the process's own figure, which r-engine
-- does not model (it reports itself and answers 0).
Method("Stats", "GetMemoryUsageMbForTag", function(_, ...)
	CastAll({ { "DeveloperMemoryTag" } }, ...)
	return 0
end)
Method("Stats", "GetTotalMemoryUsageMb", function()
	Missing("Stats", "GetTotalMemoryUsageMb")
	return 0
end)

-- Teams:RebalanceTeams moves no player of a client (not measured on a server with players); ReplicatedFirst's default
-- loading screen is a client's GUI, its removal nothing to see here (a server answers too); Lighting:GetMoonPhase reads 0.75
-- at every time of day and latitude.
Method("Teams", "RebalanceTeams", function()
	if OnServer() and #game:GetService("Players"):GetPlayers() > 0 then
		Missing("Teams", "RebalanceTeams")
	end
end)
Method("ReplicatedFirst", "RemoveDefaultLoadingScreen", function() end)
Method("Lighting", "GetMoonPhase", function()
	return 0.75
end)

-- SoundService's listener: Camera until set; SetListener(type, value) takes a CFrame for CFrame, a BasePart or Model for the
-- Object types ("SoundService:SetListener called with an incorrect argument." without one, "SoundService:SetListener value
-- given is not a valid CFrame when given Enum.ListenerType.CFrame" for anything else there), and GetListener answers it. The
-- engine keeps the choice too (R.SoundListener: world/sound.rs Listener), where a recording reads where the listener is. (The
-- mixer's clock, GetMixerTime, is the audio device's: not emulated.)
-- ListenerType, ListenerCFrame and ListenerObject are another choice, which GetListener does not answer and SetListener does not
-- write (Studio 0.751.630, the recording docs_input_play_3; their page: "This property may not yet be enabled for all creators. Until
-- full rollout, use SoundService:GetListener() and SoundService:SetListener() instead"): they keep what a script writes, and
-- GetListener's, "the current listener type used by Sounds", is where the world is heard from.
Method("SoundService", "GetListener", function(Self)
	local Listener = (R.Kept(Self) or {}).Listener
	if not Listener then
		return Enum.ListenerType.Camera, nil
	end
	return Listener[1], Listener[2]
end)
Method("SoundService", "SetListener", function(Self, Type, ...)
	Type = CastAll({ { "ListenerType" } }, Type)
	local Value = ...
	if Type ~= Enum.ListenerType.Camera then
		if Value == nil then
			error("SoundService:SetListener called with an incorrect argument.", 0)
		elseif Type == Enum.ListenerType.CFrame and typeof(Value) ~= "CFrame" then
			error("SoundService:SetListener value given is not a valid CFrame when given Enum.ListenerType.CFrame", 0)
		end
	else
		Value = nil
	end
	R.Kept(Self, true).Listener = { Type, Value }
	R.SoundListener(Type.Name, Value)
end)
-- (ListenerObject "can only be set to Instances with a position, such as a BasePart or an Attachment": a Folder raises this on a
-- client and on a server, the recordings of studio_sound_edges)
ContentSetter("SoundService", "ListenerObject", function(_, Value)
	if typeof(Value) == "Instance" and not (Value:IsA("PVInstance") or Value:IsA("Attachment")) then
		error("SoundService.ListenerObject value given does not have a location", 0)
	end
	return Value
end)

-- MaterialService: a material's base override is the material's name until SetBaseMaterialOverride names another (any text,
-- "" too); Neon, Glass, ForceField, Air and Water refuse ("GetBaseMaterialOverride failed: Material 'Neon' is not supported.").
-- An override is the service's own property of that material (BrickName), where a place file saves it; scripts reach it through
-- these two methods alone ("not scriptable but can read and write using" them: the class's reference page).
-- GetMaterialVariant(material, name) finds a MaterialVariant of that name and base material anywhere under MaterialService (not
-- under the Workspace), of several the one made last (R.CountingVariant); the material is an item, its name or its value. What an override draws is the
-- renderer's.
local UnsupportedMaterials = { Neon = true, Glass = true, ForceField = true, Air = true, Water = true }
local function OverrideMaterial(Name, ...)
	local Material = CastAll({ { "Material" } }, ...)
	if UnsupportedMaterials[Material.Name] then
		error(`{Name} failed: Material '{Material.Name}' is not supported.`, 0)
	end
	return Material
end
Method("MaterialService", "GetBaseMaterialOverride", function(Self, ...)
	local Material = OverrideMaterial("GetBaseMaterialOverride", ...)
	return R.RawGet(Self, `{Material.Name}Name`, true) or Material.Name
end)
Method("MaterialService", "SetBaseMaterialOverride", function(Self, Material, Name)
	Name = Cast.string(Name, 2)
	Material = OverrideMaterial("SetBaseMaterialOverride", Material)
	R.RawSet(Self, `{Material.Name}Name`, Name, "unsignalled")
end)
Method("MaterialService", "GetMaterialVariant", function(Self, ...)
	local Material, Name = CastAll({ { "Material" }, { "string" } }, ...)
	return R.CountingVariant(Self, Name, Material.Name)
end)

-- A Tool's Activate and Deactivate fire Activated and Deactivated when it is equipped (in a model with a Humanoid that holds it:
-- services/tools.rs) and enabled (ManualActivationOnly does not stop them; a disabled tool's Activate fires nothing, its Deactivate
-- taken alike, not measured); unequipped, in the Workspace or in a model whose Humanoid cannot hold it, nothing.
-- (R.ToolActivate looks at Enabled too, and fires on a server's client)
Method("Tool", "Activate", function(Self)
	if R.ToolEquipped(Self) then
		R.ToolActivate(Self, "Activated")
	end
end)
Method("Tool", "Deactivate", function(Self)
	if R.ToolEquipped(Self) then
		R.ToolActivate(Self, "Deactivated")
	end
end)

-- TeleportOptions' teleport data: any value but nil, copied as BindableEvent:Fire copies it, at the write and for each read.
Method("TeleportOptions", "SetTeleportData", function(Self, Data)
	if Data == nil then
		error("Argument 1 missing or nil", 0)
	end
	Extra(Self).TeleportData = table.pack(R.Copied(Data))
end)
Method("TeleportOptions", "GetTeleportData", function(Self)
	local Data = Extra(Self).TeleportData
	if not Data then
		return nil
	end
	return R.Copied(Data[1])
end)

-- A playing client's DataStore options: metadata a dictionary, copied at the write and each read ({} until set; a server's are
-- server.luau's, loaded after this file, with the stores' own limits); the experimental features a dictionary, taken.
for _, Class in { "DataStoreSetOptions", "DataStoreIncrementOptions" } do
	Method(Class, "SetMetadata", function(Self, ...)
		local Attributes = CastAll({ { "Dictionary" } }, ...)
		Extra(Self).Metadata = R.Copied(Attributes)
	end)
	Method(Class, "GetMetadata", function(Self)
		return R.Copied(Extra(Self).Metadata or {})
	end)
end
Method("DataStoreOptions", "SetExperimentalFeatures", function(_, ...)
	CastAll({ { "Dictionary" } }, ...)
end)

-- WireframeHandleAdornment's lines, paths and texts are kept in Rust (world/wireframe.rs), each in the Color3, Transparency and
-- Thickness the adornment has at the call (the docs: those "only affect subsequent draws"); points are Vector3s, else "Variant cast failed".
local function Points(Value)
	Cast.Array(Value, 1)
	local Flat = table.create(#Value * 3)
	for _, Point in Value do
		if typeof(Point) ~= "Vector3" then error("Variant cast failed", 0) end
		table.insert(Flat, Point.X); table.insert(Flat, Point.Y); table.insert(Flat, Point.Z)
	end
	return Flat
end
local function Draw(Self, Flat, Joined) local C = Self.Color3; R.WireframeAdd(Self, Flat, Joined, C.R, C.G, C.B, Self.Transparency, Self.Thickness) end
Method("WireframeHandleAdornment", "AddLine", function(Self, ...)
	local From, To = CastAll({ { "Vector3" }, { "Vector3" } }, ...); Draw(Self, { From.X, From.Y, From.Z, To.X, To.Y, To.Z }, "pairs")
end)
Method("WireframeHandleAdornment", "AddLines", function(Self, Value) Draw(Self, Points(Value), "pairs") end)
Method("WireframeHandleAdornment", "AddPath", function(Self, Value, Loop)
	CastAll({ { "Array" }, { "bool" } }, Value, Loop); Draw(Self, Points(Value), if Loop then "loop" else "path")
end)
Method("WireframeHandleAdornment", "AddText", function(Self, ...)
	local Point, Text, Size = CastAll({ { "Vector3" }, { "string" }, { "float", 12 } }, ...)
	local C = Self.Color3; R.WireframeText(Self, Point.X, Point.Y, Point.Z, Text, Size, C.R, C.G, C.B, Self.Transparency)
end)
Method("WireframeHandleAdornment", "Clear", function(Self) R.WireframeClear(Self) end)
Method("Beam", "SetTextureOffset", function(_, ...)
	-- (an offset of whole textures draws as none)
	if CastAll({ { "float", 0 } }, ...) % 1 ~= 0 then
		Missing("Beam", "SetTextureOffset (the offset is not recorded)")
	end
end)
-- (a GeneratedFolder has no PrimaryPart to read)
Method("GeneratedFolder", "SetPrimaryPart", function()
	-- (cast as a client casts it, nil itself taken: lua/arguments.rs CHECKED_EMULATED)
end)
-- (a Dialog's players are those talking with it: the Dialog GUI's, so none)
Method("Dialog", "GetCurrentPlayers", function()
	return {}
end)

-- CustomEvent / CustomEventReceiver: SetValue keeps a value between 0 and 1 (a float32; a boolean is 1 or 0, a numeric string its
-- number, NaN kept); a receiver reads its source's value (0 with none), and its SourceValueChanged fires with the value it reads
-- when that changes, by a SetValue or a new Source (attached to an event whose value is still 0, nothing; detached, 0; the same Source
-- again keeps its place). (A SetValue to the same value fires nothing: not measured.)
local function EventValue(Event)
	return if Event then (R.Kept(Event) or {}).Value or 0 else 0
end
local function Receivers(Event) -- (when each was attached, by its slot: a receiver holds its event, which holds none of them)
	local Found = R.Kept(Event, true)
	Found.Receivers = Found.Receivers or {}
	return Found.Receivers
end
local AttachOrder = 0
ContentSetter("CustomEventReceiver", "Source", function(Self, Value)
	local Previous = RawGet(Self, "Source")
	if Previous == Value then return Value end
	if Previous then Receivers(Previous)[R.Slot(Self)] = nil end
	if typeof(Value) == "Instance" and Value:IsA("CustomEvent") then
		if AttachOrder == 0 then R.OnEventLeaves(R.EventLeaves) end
		AttachOrder += 1
		Receivers(Value)[R.Slot(Self)] = AttachOrder
	end
	local Before = EventValue(if Previous and Previous:IsA("CustomEvent") then Previous else nil)
	local After = EventValue(if typeof(Value) == "Instance" and Value:IsA("CustomEvent") then Value else nil)
	if After ~= Before then
		R.FireEvent(Self, "SourceValueChanged", After)
	end
	return Value
end)
-- The receivers attached to an event, in the order they were attached, which SetValue fires them in as well (measured,
-- kept_values.luau). A slot whose receiver was freed since is nobody's or another's
local function Attached(Event)
	local List, Slots = {}, Receivers(Event)
	for Slot, Order in Slots do
		local Receiver = R.AtSlot(Slot)
		if Receiver and Receiver:IsA("CustomEventReceiver") and RawGet(Receiver, "Source") == Event then
			table.insert(List, { Receiver, Order })
		else Slots[Slot] = nil end
	end
	table.sort(List, function(A, B) return A[2] < B[2] end)
	for Index, Entry in List do List[Index] = Entry[1] end
	return List
end
-- An event or a receiver that leaves the game, destroyed or taken out of it, lets go of the other, which SourceValueChanged tells as
-- any detaching (measured: custom_event_receivers.luau); a Source written afterwards holds
R.EventLeaves = function(Item)
	for _, Receiver in if Item:IsA("CustomEvent") then Attached(Item) else { Item } do
		Receiver.Source = nil
	end
end
Method("CustomEvent", "SetValue", function(Self, Value)
	if Value == nil then error("Argument 1 missing or nil", 0) end
	Value = if type(Value) == "boolean" then (if Value then 1 else 0) else Cast.float(Value, 1)
	if Value == Value then Value = math.clamp(Value, 0, 1) end
	Value = F32(Value)
	local Before = EventValue(Self)
	R.Kept(Self, true).Value = Value
	if Value ~= Before then
		for _, Receiver in Attached(Self) do R.FireEvent(Receiver, "SourceValueChanged", Value) end
	end
end)
Method("CustomEvent", "GetAttachedReceivers", function(Self) return Attached(Self) end)
Method("CustomEventReceiver", "GetCurrentValue", function(Self)
	local Source = RawGet(Self, "Source")
	return EventValue(if Source and Source:IsA("CustomEvent") then Source else nil)
end)

-- AccessoryDescription / MakeupDescription:GetAppliedInstance: the instance a HumanoidDescription applied to a Humanoid made for
-- it. Not under a description: "AccessoryDescription is not parented to a HumanoidDescription. Did you call ApplyDescription()?";
-- under one that is not under a Humanoid: "HumanoidDescription is not parented to a Humanoid. ..." (a MakeupDescription names
-- itself there); applied, it reports itself (applying a description is not emulated).
for _, Class in { "AccessoryDescription", "MakeupDescription" } do
	Method(Class, "GetAppliedInstance", function(Self)
		local Description = Self.Parent
		if not Description or not Description:IsA("HumanoidDescription") then
			error(`{Class} is not parented to a HumanoidDescription. Did you call ApplyDescription()?`, 0)
		elseif not Description.Parent or not Description.Parent:IsA("Humanoid") then
			error(`{if Class == "MakeupDescription" then Class else "HumanoidDescription"} is not parented to a Humanoid. Did you call ApplyDescription()?`, 0)
		end
		Missing(Class, "GetAppliedInstance")
		return nil
	end)
end

-- HumanoidDescription:GetAccessories / SetAccessories (measured likewise): the description keeps one ordered list of
-- accessories. A rigid one comes from its type's property (HatAccessory, HairAccessory, FaceAccessory, NeckAccessory,
-- ShouldersAccessory, FrontAccessory, BackAccessory, WaistAccessory: ids separated by commas, spaces around them dropped, what
-- is no number skipped), and a write of that property keeps its type's matching children and appends new ones;
-- a layered one is kept apart from the properties. GetAccessories(includeRigid) answers new tables, the list in order (the
-- layered ones alone without includeRigid): AccessoryType, AssetId, IsLayered, Position (0, 0, 0), Rotation (0, 0, 0),
-- Scale (1, 1, 1) and a layered one's Order and Puffiness (initially 1). SetAccessories(list, includeRigid)
-- reuses children in place by id. Omitted transforms and puffiness keep their values. Without includeRigid only layered
-- entries are processed. An entry is dropped unless it is a table with an
-- AccessoryType item (not Unknown; a rigid one of the eight rigid types) and a number AssetId (rounded half away from zero). An
-- entry with a number Order is layered (IsLayered may be left out), one without is rigid, and an IsLayered that says otherwise
-- drops it. Saved properties without matching children are read in the properties' order.
local RigidOrder = { "Hat", "Hair", "Face", "Neck", "Shoulder", "Front", "Back", "Waist" }
local RigidField = { Hat = "HatAccessory", Hair = "HairAccessory", Face = "FaceAccessory", Neck = "NeckAccessory", Shoulder = "ShouldersAccessory", Front = "FrontAccessory", Back = "BackAccessory", Waist = "WaistAccessory" }
-- A rigid list keeps each numeric id once. Studio keeps no fixed order. Use the written order
-- (Studio 0.751, client and server, tools/parity/probes/studio_anim_errors.luau).
local function AccessoryIds(Text)
	local Seen, Ids = {}, {}
	for Part in string.gmatch(tostring(Text or ""), "[^,]+") do
		local Id = tonumber((string.gsub(Part, "^%s*(.-)%s*$", "%1")))
		if Id and not Seen[Id] then
			Seen[Id] = true
			table.insert(Ids, Id)
		end
	end
	return Ids
end
-- Studio 0.751.0.7511605 (docs/engine.md, #218): these entries are AccessoryDescription children. The same
-- child keeps its place and transform across writes that keep its id. Clone copies the children, including layered ones.
local function AccessoryTable(Child)
	local Entry = {
		AssetId = Child.AssetId, AccessoryType = Child.AccessoryType, IsLayered = Child.IsLayered,
		Position = Child.Position, Rotation = Child.Rotation, Scale = Child.Scale,
	}
	if Entry.IsLayered then
		Entry.Order, Entry.Puffiness = Child.Order, Child.Puffiness
	end
	return Entry
end
local function Accessories(Self)
	local List, Present = {}, {}
	for _, Child in Children(Self) do
		if Child:IsA("AccessoryDescription") then
			local Entry = AccessoryTable(Child)
			table.insert(List, Entry)
			if not Entry.IsLayered then Present[Entry.AccessoryType.Name] = true end
		end
	end
	-- Older places can store a comma-separated property alone.
	for _, Type in RigidOrder do
		local Stored = RawGet(Self, RigidField[Type], true)
		if not Present[Type] and Stored and Stored ~= "" then
			for _, Id in AccessoryIds(Stored) do
				table.insert(List, {
					AssetId = Id, AccessoryType = Enum.AccessoryType[Type], IsLayered = false,
					Position = Vector3.zero, Rotation = Vector3.zero, Scale = Vector3.one,
				})
			end
		end
	end
	return List
end

-- A property write replaces its rigid type only. SetAccessories replaces all entries or just the layered ones.
local function ReplaceAccessories(Self, List, IncludeRigid, OnlyType)
	local ById, Old = {}, {}
	for _, Child in Children(Self) do
		if Child:IsA("AccessoryDescription") and (not OnlyType or not Child.IsLayered and Child.AccessoryType == OnlyType) then
			ById[Child.AssetId] = Child
			if IncludeRigid or Child.IsLayered then table.insert(Old, Child) end
		end
	end
	local Kept, Repeated = {}, false
	for _, Entry in List do
		local Child = ById[Entry.AssetId] or Create("AccessoryDescription")
		if Kept[Entry.AssetId] then Repeated = true end
		Kept[Entry.AssetId] = true
		ById[Entry.AssetId] = Child
		Child.AssetId = Entry.AssetId
		if Entry.Position then Child.Position = Entry.Position end
		if Entry.Rotation then Child.Rotation = Entry.Rotation end
		if Entry.Scale then Child.Scale = Entry.Scale end
		Child.IsLayered = Entry.IsLayered
		if Entry.IsLayered then Child.Order = Entry.Order end
		Child.AccessoryType = Entry.AccessoryType
		if Entry.Puffiness then Child.Puffiness = Entry.Puffiness end
		if not Child.Parent then R.SetParent(Child, Self) end
	end
	local Changed = {}
	for _, Child in Old do
		-- (two children may share an id, a rigid one and a layered one: the entry took the last, and the other goes, so that the same
		-- list given again leaves the same children)
		if not Kept[Child.AssetId] or ById[Child.AssetId] ~= Child then
			local Field = not Child.IsLayered and RigidField[Child.AccessoryType.Name]
			if not OnlyType and Field then Changed[Field] = true end
			Child:Destroy()
		end
	end
	-- The last entry owns the original child. Studio then restores each displaced rigid id once, in property order.
	for _, Type in RigidOrder do
		local Field = RigidField[Type]
		if Repeated and IncludeRigid then
			local Restored = {}
			for _, Entry in List do
				local Id = Entry.AssetId
				if not Entry.IsLayered and Entry.AccessoryType.Name == Type and not Restored[Id]
					and (ById[Id].IsLayered or ById[Id].AccessoryType ~= Entry.AccessoryType) then
					local Child = Create("AccessoryDescription")
					Child.AssetId, Child.AccessoryType = Id, Entry.AccessoryType
					R.SetParent(Child, Self)
					Restored[Id], Changed[Field] = true, true
				end
			end
		end
		if Changed[Field] then
			R.FireEvent(Self, "Changed", Field)
			R.FireSignal(Self:GetPropertyChangedSignal(Field))
		end
	end
end
for _, Type in RigidOrder do
	ContentSetter("HumanoidDescription", RigidField[Type], function(Self, Value)
		local List = {}
		for _, Id in AccessoryIds(Value) do
			table.insert(List, { AssetId = Id, AccessoryType = Enum.AccessoryType[Type], IsLayered = false })
		end
		ReplaceAccessories(Self, List, true, Enum.AccessoryType[Type])
		-- The getter reads the children. Only a legacy file supplies an independent string.
		return ""
	end)
end
Method("HumanoidDescription", "GetAccessories", function(Self, Include)
	Include = Cast.bool(Include, 1)
	local List = {}
	for _, Entry in Accessories(Self) do
		if Include or Entry.IsLayered then
			table.insert(List, Entry)
		end
	end
	return List
end)
local function AccessoryEntry(Given)
	if type(Given) ~= "table" then
		return nil
	end
	local Item, Id = rawget(Given, "AccessoryType"), rawget(Given, "AssetId")
	if typeof(Item) ~= "EnumItem" or Item.EnumType ~= Enum.AccessoryType or Item == Enum.AccessoryType.Unknown or type(Id) ~= "number" or Id ~= Id then
		return nil
	end
	local function Vector(Key)
		local Value = rawget(Given, Key)
		return if typeof(Value) == "Vector3" then Value else nil
	end
	local Entry = { AccessoryType = Item, AssetId = Round(Id), Position = Vector("Position"), Rotation = Vector("Rotation"), Scale = Vector("Scale") }
	local Order, Layered = rawget(Given, "Order"), rawget(Given, "IsLayered")
	Entry.IsLayered = type(Order) == "number"
	if Layered ~= nil and Layered ~= Entry.IsLayered then
		return nil
	end
	if Entry.IsLayered then
		Entry.Order = Round(Order)
		local Puffiness = rawget(Given, "Puffiness")
		Entry.Puffiness = if type(Puffiness) == "number" then Puffiness else nil
	elseif not RigidField[Item.Name] then
		return nil
	end
	return Entry
end
Method("HumanoidDescription", "SetAccessories", function(Self, List, Include)
	Include = Cast.bool(Include, 2)
	Cast.Array(List, 1)
	local Kept = {}
	for Index = 1, rawlen(List) do
		local Entry = AccessoryEntry(rawget(List, Index))
		if Entry and (Include or Entry.IsLayered) then
			table.insert(Kept, Entry)
		end
	end
	ReplaceAccessories(Self, Kept, Include)
	if Include then
		for _, Field in RigidField do
			if RawGet(Self, Field, true) then RawSet(Self, Field, "") end
		end
	end
end)

-- The data stores' and memory stores' synchronous members, a playing client's and a server's arguments alike (Studio 0.747 through
-- the capture harness, whose stores' network members answer from its own Luau while their constructors and argument casts are the engine's:
-- tools/parity/probes/stores_sync.luau). Once its arguments pass, a client raises "DataStore can't be accessed from client" (measured with
-- the harness's own stores off, of an unpublished place and of a published one; with them on the harness's client makes a store). A store's name
-- and scope are string parameters (StringParam: 5 "5", true "true", a table
-- "{}", a Vector3 "1, 2, 3", an Instance "Instance", an enum item its name, the engine's warning before a value that is no number):
-- no name raises "Argument 1 missing or nil" and no scope is "global", "" raises "DataStore name can't be empty string" ("DataStore
-- scope can't be empty string") and more than 50 bytes "DataStore name is too long" ("DataStore scope is too long"), all without a
-- position; options that are no Instance raise "Unable to cast value to Object", an Instance of another class "510: Options instance
-- not of type DataStoreOptions". A store is made once for its kind, name and scope, a child of DataStoreService named its name
-- (GetGlobalDataStore's is a DataStore named ""). GetRequestBudgetForRequestType casts its type as an enum argument.
-- SetRateLimitForRequestType casts from the last argument to the first ("Argument 3 missing or nil" with fewer than three, "Unable to
-- cast string to int"), then refuses UpdateAsync and OnUpdate ("SetRateLimitForRequestType: Does not apply to
-- DataStoreRequestType.UpdateAsync.") and a base limit out of its range ("SetRateLimitForRequestType: proposed base limit 61 for
-- DataStoreRequestType.GetAsync is out of range [0, 60]."); the ranges are Roblox's documentation's, the per-player limit's text is
-- taken as the base limit's (not measured), and the limit set is the budget GetRequestBudgetForRequestType answers from then on (the
-- documentation: it overrides the default). MemoryStoreService's GetSortedMap, GetHashMap and GetQueue cast their arguments (no name
-- "Argument 1 missing or nil", a timeout that is no number "Unable to cast string to int") and then refuse a client: "MemoryStoreService
-- must be called from a Server." (a server's structures are server.luau's; an edit run is no client); GetDistributedCounter raises "MemoryStoreDistributedCounter
-- is not enabled." on both sides once its name is cast. ListDataStoresAsync and MessagingService's methods refuse a client likewise
-- (lua/sides.rs), so a client's script reaches no store's network members. In a place that is not published (the profile's
-- game.published false; Studio 0.751 and 0.752 play tests, stores_sync.luau) a server's data store constructors raise "You must publish
-- this place to the web to access DataStore." once their arguments pass, and the memory structures' "You must publish this place to use
-- MemoryStoreService.", on a client too.
-- (a store's or a memory structure's name: server.luau's memory stores read theirs the same way)
local StoreText = StringParam.Read
R.StoreText = StoreText
R.CastAll = CastAll

-- NetworkServer:EncryptStringForPlayerId (Roblox's documentation): the string encrypted with the session key of the player in the game
-- with that UserId, or "" when there is none. No text leaves a run, so the key is a stream of r-engine's own made for each
-- player and call, and the ciphertext the call's number and the bytes in hexadecimal: no secret is kept by it.
do
	local Encrypted = 0
	Method("NetworkServer", "EncryptStringForPlayerId", function(_, ...)
		local Text, UserId = R.CastAll({ { "string" }, { "int64" } }, ...)
		if not game:GetService("Players"):GetPlayerByUserId(UserId) then
			return ""
		end
		Encrypted += 1
		local Key = Random.new(UserId + Encrypted)
		local Bytes = { string.format("%08x", Encrypted) }
		for Index = 1, #Text do
			table.insert(Bytes, string.format("%02x", bit32.bxor(string.byte(Text, Index), Key:NextInteger(1, 255))))
		end
		return table.concat(Bytes)
	end)
end
local function StoreName(Value, Label, Default, Argument)
	if Value == nil then
		if Default then
			return Default
		end
		error(`Argument {Argument} missing or nil`, 0)
	end
	local Text = StoreText(Value, Argument)
	if #Text == 0 then
		error(`DataStore {Label} can't be empty string`, 0)
	elseif #Text > 50 then
		error(`DataStore {Label} is too long`, 0)
	end
	return Text
end
local StoreInstances = {}
-- (made once for its kind, name and scope; a server's data for it is server.luau's: R.StoreMade)
local function StoreInstance(Kind, Class, Name, Scope)
	local Id = `{Kind}\0{Name}\0{Scope}`
	local Made = StoreInstances[Id]
	if not Made then
		Made = R.Create(Class)
		R.RawSet(Made, "Name", Name, true)
		R.SetParent(Made, game:GetService("DataStoreService"))
		StoreInstances[Id] = Made
		if R.StoreMade then
			R.StoreMade(Made, Kind, Name, Scope)
		end
	end
	return Made
end
local function StoreSide()
	if R.Side == "client" then
		error("DataStore can't be accessed from client", 0)
	elseif R.Unpublished then
		error("You must publish this place to the web to access DataStore.", 0)
	end
end
Method("DataStoreService", "GetDataStore", function(_, Name, Scope, Options)
	if Options ~= nil and typeof(Options) ~= "Instance" then
		error("Unable to cast value to Object", 0)
	end
	-- (an all-scopes store takes no scope: Roblox's documentation, which asks for ""; the error's text is r-engine's. server.luau's
	-- R.StoreMade takes the scope "" for one)
	local AllScopes = Options ~= nil and Options:IsA("DataStoreOptions") and Options.AllScopes
	if AllScopes then
		if Scope ~= nil and StoreText(Scope, 2) ~= "" then
			error("AllScopes: the scope must be an empty string", 0)
		end
		Scope = ""
	else
		Scope = StoreName(Scope, "scope", "global", 2)
	end
	Name = StoreName(Name, "name", nil, 1)
	if Options ~= nil and not Options:IsA("DataStoreOptions") then
		error("510: Options instance not of type DataStoreOptions", 0)
	end
	StoreSide()
	return StoreInstance("Standard", "DataStore", Name, Scope)
end)
Method("DataStoreService", "GetGlobalDataStore", function()
	StoreSide()
	return StoreInstance("Global", "DataStore", "", "global")
end)
Method("DataStoreService", "GetOrderedDataStore", function(_, Name, Scope)
	Scope = StoreName(Scope, "scope", "global", 2)
	Name = StoreName(Name, "name", nil, 1)
	StoreSide()
	return StoreInstance("Ordered", "OrderedDataStore", Name, Scope)
end)
-- The budget a minute as Roblox's documentation gives it ({base, per player}): the legacy request types' table and the Standard /
-- Ordered ones'; SetRateLimitForRequestType's limits in their place once set. Requests are never throttled and spend nothing.
local Budgets = {
	GetAsync = { 60, 10 },
	SetIncrementAsync = { 60, 10 },
	UpdateAsync = { 60, 10 },
	GetSortedAsync = { 5, 2 },
	SetIncrementSortedAsync = { 30, 5 },
	OnUpdate = { 30, 5 },
	ListAsync = { 5, 2 },
	GetVersionAsync = { 5, 2 },
	RemoveVersionAsync = { 5, 2 },
	StandardRead = { 60, 40 },
	StandardWrite = { 60, 40 },
	StandardList = { 5, 2 },
	StandardRemove = { 60, 40 },
	OrderedRead = { 60, 40 },
	OrderedWrite = { 30, 5 },
	OrderedRemove = { 30, 5 },
}
-- (the most SetRateLimitForRequestType takes: Roblox's documentation; UpdateAsync and OnUpdate take none)
local RateRanges = {
	GetAsync = { 60, 40 },
	SetIncrementAsync = { 60, 40 },
	GetSortedAsync = { 5, 2 },
	SetIncrementSortedAsync = { 30, 5 },
	ListAsync = { 5, 2 },
	GetVersionAsync = { 5, 2 },
	RemoveVersionAsync = { 5, 2 },
	StandardRead = { 10000, 200 },
	StandardWrite = { 10000, 200 },
	StandardList = { 10000, 200 },
	StandardRemove = { 10000, 200 },
	OrderedRead = { 10000, 200 },
	OrderedWrite = { 10000, 200 },
	OrderedList = { 10000, 200 },
	OrderedRemove = { 10000, 200 },
}
local RateLimits = {}
Method("DataStoreService", "GetRequestBudgetForRequestType", function(_, ...)
	local Type = CastAll({ { "DataStoreRequestType" } }, ...)
	if Type == Enum.DataStoreRequestType.OrderedList then
		-- (Roblox's documentation of the enum item: its budget reads 0)
		return 0
	end
	local Budget = RateLimits[Type.Name] or Budgets[Type.Name] or { 60, 10 }
	return Budget[1] + Budget[2] * #game:GetService("Players"):GetPlayers()
end)
Method("DataStoreService", "SetRateLimitForRequestType", function(_, ...)
	local Type, Base, PerPlayer = CastAll({ { "DataStoreRequestType" }, { "int" }, { "int" } }, ...)
	local Range = RateRanges[Type.Name]
	if not Range then
		error(`SetRateLimitForRequestType: Does not apply to DataStoreRequestType.{Type.Name}.`, 0)
	elseif Base < 0 or Base > Range[1] then
		error(`SetRateLimitForRequestType: proposed base limit {Base} for DataStoreRequestType.{Type.Name} is out of range [0, {Range[1]}].`, 0)
	elseif PerPlayer < 0 or PerPlayer > Range[2] then
		error(`SetRateLimitForRequestType: proposed per player limit {PerPlayer} for DataStoreRequestType.{Type.Name} is out of range [0, {Range[2]}].`, 0)
	end
	RateLimits[Type.Name] = { Base, PerPlayer }
end)
-- A memory structure's instance: one a name (a queue's a name and invisibility timeout), a child of MemoryStoreService named
-- "Instance" (measured, a 0.747 server: tools/parity/probes/stores_sync.luau), and whether this call made it. A server's hold
-- server.luau's data; an edit run's, made as a server makes them (Studio's edit DataModel is both sides, lua/sides.rs), report
-- their members not emulated, as an edit run's data stores do.
local MemoryInstances = {}
local function MemoryInstance(Class, Name, Extra)
	local Id = `{Class}\0{Name}\0{Extra}`
	local Made = MemoryInstances[Id]
	if Made then
		return Made, false
	end
	Made = R.Create(Class)
	R.RawSet(Made, "Name", "Instance", true)
	R.SetParent(Made, game:GetService("MemoryStoreService"))
	MemoryInstances[Id] = Made
	return Made, true
end
R.MemoryInstance = MemoryInstance
-- (a server's structures too: server.luau Memory)
local function MemorySide()
	if R.Unpublished then
		error("You must publish this place to use MemoryStoreService.", 0)
	elseif R.Side == "client" then
		error("MemoryStoreService must be called from a Server.", 0)
	end
end
R.MemorySide = MemorySide
local MemoryClasses = { GetSortedMap = "MemoryStoreSortedMap", GetHashMap = "MemoryStoreHashMap", GetQueue = "MemoryStoreQueue" }
for _, Name in { "GetSortedMap", "GetHashMap", "GetQueue" } do
	Method("MemoryStoreService", Name, function(_, Structure, Timeout)
		if Name == "GetQueue" then
			Timeout = Cast.int(Timeout, 2, 30)
		end
		Structure = StoreText(Structure, 1)
		MemorySide()
		return (MemoryInstance(MemoryClasses[Name], Structure, if Name == "GetQueue" then Timeout else nil))
	end)
end
Method("MemoryStoreService", "GetDistributedCounter", function(_, Name)
	StoreText(Name, 1)
	error("MemoryStoreDistributedCounter is not enabled.", 0)
end)

-- Player's friends (measured in a 0.747 playing client and server: tools/parity/probes/loopback/player_friends.luau and
-- player_friends_refused.luau, captured five and three times, alike). IsFriendsWith and IsFriendsWithAsync(userId), GetFriendsOnline and
-- GetFriendsOnlineAsync(maxFriends = 200), GetFriendsInServerAsync() and GetFriendsInUniverseAsync() (which take no argument)
-- check self first, then cast their argument (UserArg, FriendCount). A count over 200 warns "GetFriendsOnline only returns
-- a maximum of 200 friends", on a server too, and no more than 200 come back (Roblox's documentation). GetFriendsOnline and
-- GetFriendsInUniverseAsync are the local player's alone: on a server, or for another player, they raise after the cast and
-- the warning, and only then is a negative count refused. A negative user id answers false at once. Everything else is a
-- question the player asks the web (FriendQuestion), its friends (IsFriendsWith by either name, GetFriendsInServerAsync) or its
-- online friends (the other three). What the web answers is the profile's (profile.luau); the offline player has no friends
-- (false, empty lists), where the web refuses a client signed in to no account.
local FriendsOnlineCap = 200
-- An "int" count: nil the default, a number rounded half away from zero, NaN, the infinities and numbers out of int's range
-- -2^31; true 1, false 0; a string only a whole decimal in int's range
local function FriendCount(Value)
	local Kind = type(Value)
	if Value == nil then
		return FriendsOnlineCap
	elseif Kind == "boolean" then
		return if Value then 1 else 0
	elseif Kind == "number" then
		local Whole = if Value < 0 then -math.floor(-Value + 0.5) else math.floor(Value + 0.5)
		return if Whole ~= Whole or Whole < -2 ^ 31 or Whole >= 2 ^ 31 then -2 ^ 31 else Whole
	elseif Kind == "string" then
		local Count = tonumber((R.Int64Argument(Value, 1)))
		if Count and Count >= -2 ^ 31 and Count < 2 ^ 31 then
			return Count
		end
	end
	error(`Unable to cast {CastName(Value)} to int`, 0)
end
-- A question the player asks the web about its friends (Kind "friends") or its online friends ("online"). Its first one of a
-- kind waits for the answer, here a resumption; where the thread cannot yield it raises "thread is not yieldable", the question
-- still asked, so a question of that kind in the same frame waits and one in a later frame has its answer. Later questions
-- answer at once: the online friends for 30 s (Roblox's documentation: GetFriendsOnlineAsync's cache), the friends for good
-- (its documentation: "results are cached"). Each player asks its own (a client asked again for another player's friends).
local function FriendQuestion(Self, Kind)
	local Data = R.Kept(Self, true)
	local Asked = Data.FriendQuestions
	if not Asked then
		Asked = {}
		Data.FriendQuestions = Asked
	end
	local Now = time()
	local Question = Asked[Kind]
	if Question == nil or (Kind == "online" and Now - Question.At >= 30) then
		Question = { At = Now, Waiting = true }
		Asked[Kind] = Question
	end
	if Question.Waiting then
		if Question.At == Now then
			if not coroutine.isyieldable() then
				error("thread is not yieldable", 0)
			end
			task.wait()
		end
		Question.Waiting = false
	end
end
for _, Name in { "IsFriendsWith", "IsFriendsWithAsync" } do
	Method("Player", Name, function(Self, UserId)
		if UserArg(UserId) < 0 then
			return false
		end
		FriendQuestion(Self, "friends")
		return false
	end)
end
for _, Name in { "GetFriendsOnline", "GetFriendsOnlineAsync" } do
	Method("Player", Name, function(Self, MaxFriends)
		local Count = FriendCount(MaxFriends)
		if Count > FriendsOnlineCap then
			R.LogLine("warn", `GetFriendsOnline only returns a maximum of {FriendsOnlineCap} friends`, nil)
		end
		if Self ~= R.LocalPlayer() then
			error("GetFriendsOnline must be invoked on the Local Player", 0)
		elseif Count < 0 then
			error("GetFriendsOnline maxFriends argument can not be negative", 0)
		end
		FriendQuestion(Self, "online")
		return {}
	end)
end
Method("Player", "GetFriendsInServerAsync", function(Self)
	FriendQuestion(Self, "friends")
	return {}
end)
Method("Player", "GetFriendsInUniverseAsync", function(Self)
	if Self ~= R.LocalPlayer() then
		error("GetFriendsInUniverse must be invoked on the Local Player", 0)
	end
	FriendQuestion(Self, "online")
	return {}
end)
-- (profile.luau reads the cast arguments as these do)
R.FriendUser = UserArg
R.FriendCount = function(Value)
	return math.min(FriendCount(Value), FriendsOnlineCap)
end

-- Decal.ColorMap is its Texture under another name (derived.rs): a write drops an EditableImage Texture or TextureContent shows, and it
-- reads "" while one is shown, as Texture does (measured in Roblox 0.747: decal_color_map.luau)
ContentSetter("Decal", "ColorMap", function(Self, Value) Unshow(Self, "Texture") return Value end, true)
R.ContentGetter("Decal", "ColorMap", function(Self, Value) return if ShownImage(Self, "Texture") then "" else Value end)
-- A clone of an instance one of whose properties shows an EditableImage shows the image too, written or destroyed since, and reads ""
-- for its string id (measured in Roblox 0.747: an ImageLabel, an ImageButton inside a Frame, a Decal, a MeshPart and a
-- SurfaceAppearance; image_clone.luau); its later writes reach the copy as the template's do. A clone also has a CustomEvent's value,
-- a HapticEffect's waveform (measured: kept_values.luau), a table of its own for each
R.OnKeptClone(function(Original, Copy)
	local From = R.Kept(Original)
	for _, Name in { "Value", "Waveform" } do
		local Value = From[Name] if Value ~= nil then R.Kept(Copy, true)[Name] = if type(Value) == "table" then table.clone(Value) else Value end
	end
	if not From.Shown or next(From.Shown) == nil then return end
	local Shown = table.clone(From.Shown)
	ImageData(Copy).Shown = Shown
	local Slot = R.ShowsImage(Copy)
	for _, Image in Shown do
		if typeof(Image) == "Content" then
			continue -- (a data-model copy's: nothing writes it)
		end
		local Data = ImageData(Image)
		Data.Users = Data.Users or {}
		Data.Users[Slot] = true
	end
end)

-- GuiService:GetInsetArea (InsetArea, declared above) in a playing client's ScreenGui coordinates, where y is measured from the top
-- bar's inset (GetGuiInset): with Roblox's top bar (device.topbarInset > 0, a playing client) None and DeviceSafeInsets are the whole
-- screen (0, -inset, width, height - inset), CoreUISafeInsets the screen below the bar (0, 0, width, height - inset), and
-- TopbarSafeInsets the bar's band right of Roblox's buttons (TopbarInset.Min.X, -inset, width, 0); a client without a top bar answers
-- the whole screen (0, 0, width, height) for each. The argument is an item, its name or its value; another value raises "Unable to cast
-- string to ScreenInsets", none "Argument 1 missing or nil" (measured in Roblox 0.747 with its core scripts, rendered 1280 x 720
-- and 844 x 390 touch clients, and a client without them: tools/parity/probes/topbar_inset.luau). A cutout is in None's area only.
InsetArea = function(Insets)
	local Name = CastEnum("ScreenInsets", Insets, 1).Name
	-- (the screen as it is now: a resized window's)
	local Width, Height = R.Screen()
	local Inset, Left, Top = Options.TopbarInset, Options.SafeLeft, Options.SafeTop
	local Right, Bottom = Width - Left - Options.SafeRight, Height - Top - Options.SafeBottom - Inset
	if Name == "None" then -- (a cutout too: "-59, -58, 792, 334" on the docs' phone)
		return Rect.new(0 - Left, 0 - Top - Inset, Width - Left, Height - Top - Inset)
	end
	local Band = Name == "TopbarSafeInsets" and Inset > 0
	return Rect.new(if Band then R.TopbarStart() else 0, if Name == "CoreUISafeInsets" then 0 else 0 - Inset, Right, if Band then 0 else Bottom)
end

-- CollectionService:CreateCollection(query, root): a CollectionHandle over a QueryDescendants query below root (the Workspace when
-- root is nil or left out), whose members services/collections.rs keeps. The handle reads typeof CollectionHandle and tostring
-- Collection; Query and Root are read-only ("Collection.Query is read-only and cannot be written to"), GetCount and Destroy its
-- methods (on another self "invalid argument #1 to 'GetCount' (CollectionHandle expected, got Instance)" at the caller, none
-- "missing argument #1 ..."), any other key "X is not a valid member of CollectionHandle", a key that is no string Luau's "invalid
-- argument #2 (string expected, got number)". A function may be assigned once to OnAdded, OnRemoved, OnChanged, OnItemAdded or
-- OnItemRemoved ("Callback OnAdded already assigned"); another value raises "Expected function, got number", another name that
-- starts with On "OnFoo cannot be assigned to", any other "Foo is not a valid signal name, must start with 'On'", and each reads
-- as no member. After Destroy (or its root's) every member raises "Collection does not exist". The root is cast first ("Unable to
-- cast value to Object"), then the query ("Argument 1 missing or nil"; a number reads as its text), and a malformed query raises
-- QueryDescendants' words (measured in Roblox 0.747, a client and a server: tools/parity/probes/collection_handles.luau).
local CollectionIds = setmetatable({}, { __mode = "k" })
local Collections = {}
local CollectionCallbacks = { OnAdded = true, OnRemoved = true, OnChanged = true, OnItemAdded = true, OnItemRemoved = true }
-- (R's collection functions answer a value, or nil and the error, raised here as the engine raises: no position)
local function Answer(Value, Error)
	if Error ~= nil then
		error(Error, 0)
	end
	return Value
end
local function CollectionSelf(Name, ...)
	local Id = CollectionIds[(...)]
	if Id then
		return Id
	elseif select("#", ...) == 0 then
		error(`missing argument #1 to '{Name}' (CollectionHandle expected)`, 3)
	end
	error(`invalid argument #1 to '{Name}' (CollectionHandle expected, got {typeof((...))})`, 3)
end
local CollectionMethods = {
	-- (the members as the call finds them, the callback under a C call, so it cannot yield: documented, not measured)
	ForEach = function(...)
		local Members = Answer(R.CollectionMembers(CollectionSelf("ForEach", ...)))
		local Callback = select(2, ...)
		if type(Callback) ~= "function" then
			error(`Expected function, got {typeof(Callback)}`, 0)
		end
		local Index = 0
		string.gsub(string.rep(" ", #Members), " ", function()
			Index += 1
			Callback(Members[Index])
			return nil
		end)
	end,
	GetCount = function(...)
		return Answer(R.CollectionCount(CollectionSelf("GetCount", ...)))
	end,
	Destroy = function(...)
		Answer(R.CollectionDestroy(CollectionSelf("Destroy", ...)))
	end,
}
local function NewCollection(Id)
	local Handle = newproxy(true)
	local Meta = getmetatable(Handle)
	local Assigned = {}
	Meta.__type = "CollectionHandle"
	Meta.__index = function(_, Key)
		if type(Key) ~= "string" then
			error(`invalid argument #2 (string expected, got {typeof(Key)})`, 2)
		elseif Key == "Query" then
			return Answer(R.CollectionQuery(Id))
		elseif Key == "Root" then
			return Answer(R.CollectionRoot(Id))
		elseif Key == "Enabled" then
			return Answer(R.CollectionEnabled(Id))
		end
		local Found = CollectionMethods[Key]
		if Found == nil then
			error(`{Key} is not a valid member of CollectionHandle`, 0)
		end
		return Found
	end
	Meta.__newindex = function(_, Key, Value)
		if Key == "Query" or Key == "Root" then
			error(`Collection.{Key} is read-only and cannot be written to`, 0)
		elseif Key == "Enabled" then
			if type(Value) ~= "boolean" then
				error(`Expected boolean, got {typeof(Value)}`, 0)
			end
			Answer(R.CollectionEnabled(Id, Value))
			return
		elseif type(Value) ~= "function" then
			error(`Expected function, got {typeof(Value)}`, 0)
		elseif type(Key) ~= "string" or string.sub(Key, 1, 2) ~= "On" then
			error(`{tostring(Key)} is not a valid signal name, must start with 'On'`, 0)
		elseif not CollectionCallbacks[Key] then
			error(`{Key} cannot be assigned to`, 0)
		elseif Assigned[Key] then
			error(`Callback {Key} already assigned`, 0)
		end
		Answer(R.CollectionCallback(Id, Key, Value))
		Assigned[Key] = true
	end
	Meta.__tostring = function()
		return "Collection"
	end
	Meta.__metatable = "The metatable is locked"
	R.Register(Handle, "CollectionHandle")
	CollectionIds[Handle] = Id
	Collections[Id] = Handle
	return Handle
end
Method("CollectionService", "CreateCollection", function(_, Query, Root)
	if Root == nil then
		Root = workspace
	elseif typeof(Root) ~= "Instance" then
		error("Unable to cast value to Object", 0)
	end
	return NewCollection(Answer(R.CollectionCreate(StringParam.Read(Query, 1), Root)))
end)
R.CollectionHandles = function(Instance)
	local Found = {}
	for _, Id in Answer(R.CollectionsOf(Instance)) do
		table.insert(Found, Collections[Id])
	end
	return Found
end

-- TeleportService's calls that ask the web (measured in a 0.747 playing client and a server: tools/parity/probes/teleport_calls.luau).
-- TeleportAsync(placeId, players, options) casts from the last argument to the first: the options nil or an Instance, the players a
-- list ("Unable to cast value to Objects") of nils and Instances ("Unable to cast value to Object"), the place an int64. A client is
-- then refused ("TeleportUnknown must be called from a Server"), as ReserveServer and ReserveServerAsync refuse one after their cast.
-- A server's checks and its requests are server.luau's; an edit run's calls report themselves not emulated.
do
	-- (an int64 argument: a number rounded half away from zero, NaN, the infinities and numbers out of its range -2^63; true 1; a
	-- string only a whole decimal)
	function Cast.Place(Value, Index)
		if type(Value) == "boolean" then
			return if Value then 1 else 0
		elseif type(Value) == "string" then
			local Id = tonumber((R.Int64Argument(Value, Index)))
			if not Id then
				error("Unable to cast string to int64", 0)
			end
			return Id
		end
		local Place = Cast.int64(Value, Index)
		return if Place ~= Place or Place >= 2 ^ 63 or Place < -2 ^ 63 then -2 ^ 63 else Place
	end
	function Cast.Objects(Value, Index)
		if Value == nil then
			error(`Argument {Index} missing or nil`, 0)
		elseif type(Value) ~= "table" or (rawlen(Value) == 0 and next(Value) ~= nil) then
			error("Unable to cast value to Objects", 0)
		end
		for Position = 1, rawlen(Value) do
			Cast.Object(rawget(Value, Position))
		end
		return Value
	end
	R.TeleportArguments = function(...)
		return CastAll({ { "Place" }, { "Objects" }, { "Object" } }, ...)
	end
	R.PlaceArgument = function(...)
		return CastAll({ { "Place" } }, ...)
	end
	-- (ReserveServer's refusal costs a client 4.9 us in all, what this cast and error cost)
	local function Refused(Text, Price)
		if not game:GetService("RunService"):IsServer() then
			if Price then
				Charge(Price)
			end
			error(Text, 0)
		end
	end
	Method("TeleportService", "TeleportAsync", function(_, ...)
		R.TeleportArguments(...)
		Refused("TeleportUnknown must be called from a Server", Cost.TeleportRefusedClient)
		Missing("TeleportService", "TeleportAsync")
	end)
	for _, Name in { "ReserveServer", "ReserveServerAsync" } do
		Method("TeleportService", Name, function(_, ...)
			R.PlaceArgument(...)
			Refused("TeleportService:ReserveServer can only be called by the server.")
			Missing("TeleportService", Name)
		end)
	end
end

-- Player:LoadCharacter and its family on a client: refused, all five with one text (measured in Roblox 0.747, a playing client:
-- tools/parity/probes/loopback/character_load.luau; LoadCharacterBlocking to code holding LocalUser: character_blocking.luau). A server
-- loads (server.luau); an edit run reports them as not emulated.
do
	local Refusal = "LoadCharacter can only be called by the backend server"
	for _, Name in { "LoadCharacter", "LoadCharacterAsync", "LoadCharacterWithHumanoidDescription", "LoadCharacterWithHumanoidDescriptionAsync", "LoadCharacterBlocking" } do
		Method("Player", Name, function()
			if R.Side == "client" then
				error(Refusal, 0)
			end
			Missing("Player", Name)
		end)
	end
	-- (LoadCharacterBlocking is guarded, lua/capabilities.rs EMULATED: a game script lacks its capability, LocalUser, on both sides
	-- and gets the guard's text, measured. Code holding it, the command bar's identity 4 and up, gets the refusal above on a client
	-- and a load on a server (server.luau), measured at identity 4 in Roblox 0.747: tools/parity/probes/character_blocking.luau
	-- on a client; on a server src/server_tests.rs, as r-engine's server runs of a probe have no player while the capture's server has
	-- its client's.)
	-- Humanoid:EquipTool and UnequipTools (services/tools.rs), after a client's casts of their arguments (lua/arguments.rs
	-- CHECKED_STAND_INS); the moves they make are the caller's to pay
	Method("Humanoid", "EquipTool", function(Self, Tool)
		R.EquipTool(Self, Tool)
	end)
	Method("Humanoid", "UnequipTools", function(Self)
		R.UnequipTools(Self)
	end)
end

-- A client that did not arrive by a teleport has no arriving GUI: nil, at once, a SetTeleportGui of its own not taken for one
-- (measured, a 0.747 playing client: tools/parity/probes/teleport_arriving.luau). Not measured on a server: reported there.
Method("TeleportService", "GetArrivingTeleportGui", function()
	if R.Side ~= "client" then
		Missing("TeleportService", "GetArrivingTeleportGui")
	end
	return nil
end)
-- UserSettings():IsUserFeatureEnabled: "This will throw an error if the user feature does not exist" (Roblox's reference, UserSettings),
-- and r-engine has none, so every name raises. Scripts that ask read it in a pcall and take an error as off.
Method("UserSettings", "IsUserFeatureEnabled", function(_, Name)
	error(`Flag {StringParam.Read(Name, 1)} does not exist`, 0)
end)

-- What Roblox's web answers when it cannot be reached: the request waits as long as a client's failed connection takes, then raises
-- the client's error (measured, 0.747 client and server with every web request sent to a closed port, two takes alike:
-- GroupService:GetGroupInfoAsync and Players:GetHumanoidDescriptionFromUserIdAsync 2.0 s, ConfigService:GetConfigAsync 30 s).
-- A client profile's `web` answers in its place (profile.luau).
R.NoWeb = function(Message, Seconds)
	task.wait(Seconds)
	error(Message, 0)
end
-- ConfigService:GetConfigAsync on a server: the experience's config is the web's, so it fails after 30 s, as a server of a place
-- that has none (an unpublished one) fails with or without the web (measured as R.NoWeb's); a client is refused first (sides.rs)
Method("ConfigService", "GetConfigAsync", function()
	if R.Side == "server" then
		return R.NoWeb("ConfigService: Failed to load config", 30)
	end
	Missing("ConfigService", "GetConfigAsync")
	return nil
end)

-- A live engine's downloads (fetches.rs): a call that needs an asset's file on its way waits for it, a frame at a time. Without
-- them (R.LiveFetches nil) the call downloads it itself.
R.AwaitAsset = function(Kind, Uri)
	if R.AssetFetching(Kind, Uri, true) and coroutine.isyieldable() then
		repeat task.wait() until not R.AssetFetching(Kind, Uri, false)
	end
end
-- A request for an asset is independent of the calling thread. Callers asking for
-- the same clip share its reply. The sequence provider can already return its root.
do
	local Clips = {}
	R.WaitProviderFile = function(Uri, Sequence)
		local Key = R.BeginProviderFile(Uri, Sequence)
		if not Key then
			task.wait()
			if R.LiveFetches then R.AwaitAsset("animation", Uri) end
			if Sequence then return R.KeyframeSequence(Uri) end
			return R.AnimationClip(Uri)
		end
		-- The download may have failed before this worker got a turn. In that case
		-- only the original readers still belong to it, and a retry starts a new group.
		local Group = if Sequence then nil else Clips[Key]
		if not Group or (Group.Request and R.ProviderFileFailed(Group.Request)) then
			local Request = if R.LiveFetches then R.SubmitProviderFile(Key) else nil
			Group = { Request = Request, Readers = {} }
			if not Sequence then Clips[Key] = Group end
			R.StartAssetRequest(function()
				local Result, Message, Done
				repeat
					task.wait()
					if not Request then break end
					Done, Message = R.PollProviderFile(Request, Key)
				until Done
				if not Message then
					if Sequence then
						Result, Message = R.KeyframeSequence(Key, false)
					else
						Result, Message = R.AnimationClip(Key)
					end
				end
				if Clips[Key] == Group then Clips[Key] = nil end
				for _, Reader in Group.Readers do
					local Thread = Reader[1]
					if Thread then R.ResumeAssetWaiter(Thread, Result, Message) end
				end
			end)
		end
		if not coroutine.isyieldable() then error("thread is not yieldable", 0) end
		local Reader = { coroutine.running() }
		table.insert(Group.Readers, Reader)
		local Item, Message = coroutine.yield()
		Reader[1] = nil -- An earlier resume can have reached another yield before the file arrives.
		return Item, Message
	end
end

-- The host may deliver a failure and retry the file before this reader
-- resumes. The receipt belongs to the original request, not the filename.
R.WaitEditableFile = function(Kind, Uri)
	local Request = R.BeginEditableFile(Kind, Uri)
	if not Request or not coroutine.isyieldable() then return nil end
	while true do
		task.wait()
		local Done, Problem = R.PollEditableFile(Request)
		if Done then return Request, Problem end
	end
end

-- The mesh members (meshes.rs, Rust) wait for their mesh's file before they run
if R.LiveFetches then
	for _, Name in { "CreateEditableMeshAsync", "CreateMeshPartAsync" } do
		local Inner = R.RustMethod("AssetService", Name)
		if Inner then
			Method("AssetService", Name, function(Self, Source, Options)
				local Uri = if type(Source) == "string" then Source
					elseif type(Source) == "number" then `rbxassetid://{Source}`
					elseif typeof(Source) == "Content" and Source.SourceType == Enum.ContentSourceType.Uri then Source.Uri
					else nil
				local Request = if Uri then R.WaitEditableFile("mesh", Uri) else nil
				return Inner(Self, Source, Options, Request)
			end)
		end
	end
end

-- TestService's Output lines (measured, Studio 0.750: a server Script in a play session and the edit DataModel, alike, read
-- through LogService.MessageOut): `TestService: <text>`, or with a source instance `TestService.<its Name>(<line>): <text>`
-- (the line 0 when none is given; an int as a client casts one: rounded half away from zero, -2147483648 past an int's range and
-- for nan, a boolean 1 or 0). Message is an info line, Error an error line, Warn a warning and Check an error line when the
-- condition is false (a bool as a client casts one: a number other than 0, the string "true"); a condition that holds writes
-- nothing. Nothing raises. The arguments are checked as a client checks them first (lua/arguments.rs CHECKED_EMULATED).
local function TestServiceLineNumber(Line)
	if Line == nil then
		return 0
	elseif type(Line) == "boolean" then
		return if Line then 1 else 0
	end
	local Read = tonumber(Line)
	if Read == nil or Read ~= Read then
		return -2147483648
	end
	Read = if Read < 0 then -math.floor(-Read + 0.5) else math.floor(Read + 0.5)
	return if Read >= 2147483648 or Read < -2147483648 then -2147483648 else Read
end
local function TestServiceLine(Kind, Message, Source, Line)
	local Text = if typeof(Source) == "Instance" then `TestService.{Source.Name}({TestServiceLineNumber(Line)}): {Message}` else `TestService: {Message}`
	R.LogLine(Kind, Text, nil)
end
local function TestServiceHolds(Condition)
	if type(Condition) == "number" then
		return Condition ~= 0
	elseif type(Condition) == "string" then
		return Condition == "true"
	end
	return Condition == true
end
Method("TestService", "Message", function(_, Message, Source, Line)
	TestServiceLine("info", Message, Source, Line)
end)
Method("TestService", "Error", function(_, Message, Source, Line)
	TestServiceLine("error", Message, Source, Line)
end)
Method("TestService", "Warn", function(_, Condition, Message, Source, Line)
	if not TestServiceHolds(Condition) then
		TestServiceLine("warn", Message, Source, Line)
	end
end)
Method("TestService", "Check", function(_, Condition, Message, Source, Line)
	if not TestServiceHolds(Condition) then
		TestServiceLine("error", Message, Source, Line)
	end
end)

-- Humanoid:AddAccessory (measured, a 0.747 server and playing client alike, two takes of each:
-- tools/parity/probes/humanoid_accessories.luau, humanoid_accessory_welds.luau): anything but an Accoutrement (Accessory, Hat), nil
-- too, raises "AddAccessory should be passed a valid Accessory object." The accessory is put into the Humanoid's parent when that is a
-- Model and the accessory is not already in a model or folder holding a Humanoid (one out of the DataModel, in a Folder, in
-- ReplicatedStorage moves; one in another character, or in this one, stays); a loose Humanoid, or one in a Folder, moves nothing.
-- Joining it to the character is the move's (services/accessories.rs).
Method("Humanoid", "AddAccessory", function(Self, Accessory)
	if typeof(Accessory) ~= "Instance" or not Accessory:IsA("Accoutrement") then
		error("AddAccessory should be passed a valid Accessory object.", 0)
	end
	local Character = Self.Parent
	local Holder = Accessory.Parent
	if Character and Character:IsA("Model") and not (Holder and Holder:FindFirstChildOfClass("Humanoid")) then
		Accessory.Parent = Character
	end
end)

-- UIDragDetector:GetReferencePosition and GetReferenceRotation, as Roblox documents them: the Position and Rotation of ReferenceUIInstance where
-- it is set, else of the GuiObject that holds the dragged object, else of the dragged object itself (the detector's parent). Of a
-- detector that drags nothing the documentation says nothing: it reports itself and answers zero, as before.
local function DragReference(Detector)
	local Reference = RawGet(Detector, "ReferenceUIInstance")
	if Reference then
		return Reference
	end
	local Dragged = Detector.Parent
	if not (Dragged and Dragged:IsA("GuiObject")) then
		return nil
	end
	local Holder = Dragged.Parent
	return if Holder and Holder:IsA("GuiObject") then Holder else Dragged
end
Method("UIDragDetector", "GetReferencePosition", function(Self)
	local Reference = DragReference(Self)
	if Reference then
		return RawGet(Reference, "Position") or UDim2.new()
	end
	Missing("UIDragDetector", "GetReferencePosition")
	return UDim2.new()
end)
Method("UIDragDetector", "GetReferenceRotation", function(Self)
	local Reference = DragReference(Self)
	if Reference then
		return RawGet(Reference, "Rotation") or 0
	end
	Missing("UIDragDetector", "GetReferenceRotation")
	return 0
end)

-- Members written from Roblox's reference alone (create.roblox.com/docs/reference/engine/classes), each with the sentence it follows;
-- what the reference leaves open reports itself.

-- Humanoid: "This method removes all Accessory objects worn by the humanoid's parent" "by calling Instance:Destroy() on them"
Method("Humanoid", "RemoveAccessories", function(Self)
	if Self.Parent then
		for _, Accessory in Self:GetAccessories() do
			Accessory:Destroy()
		end
	end
end)

-- DataModel: "This function will always return a blank string."
Method("DataModel", "GetMessage", function()
	return ""
end)

-- (ProximityPrompt:InputHoldBegin and InputHoldEnd are world/interact.rs's, with the prompts a key presses)

-- The methods from here to the notifications do what Roblox's API reference says of them (creator-docs 998990ac, quoted); their casts
-- are those a client makes (tools/parity/probes/argument_checks_members.luau).
-- Player:DistanceFromCharacter: "the distance between the character's head and the given Vector3 point, or 0 if the player has no
-- Character" (0 as well for a character without a head, which it leaves open)
Method("Player", "DistanceFromCharacter", function(Self, ...)
	local Point = CastAll({ { "Vector3" } }, ...)
	local Character = RawGet(Self, "Character")
	local Head = Character and Character:FindFirstChild("Head")
	return if Head and Head:IsA("BasePart") then (Head.Position - Point).Magnitude else 0
end)

-- Humanoid:GetLimb: "It works for both R15 and R6 rigs" and "will throw an error if the part's parent is not set to the humanoid's
-- parent" (its text is r-engine's own); Enum.Limb: "Torso ... includes UpperTorso and LowerTorso for R15 rigs", an arm its UpperArm,
-- LowerArm and Hand, a leg its UpperLeg, LowerLeg and Foot, Unknown "if a part is not a limb". Humanoid:GetBodyPartR15: "what
-- BodyPartR15 a Part is, or BodyPartR15.Unknown if the part is not an R15 body part". A part is the limb its name says.
do
	local Limbs = { Head = "Head", Torso = "Torso", UpperTorso = "Torso", LowerTorso = "Torso" }
	local BodyParts = { Head = "Head", UpperTorso = "UpperTorso", LowerTorso = "LowerTorso", HumanoidRootPart = "RootPart" }
	for _, Side in { "Left", "Right" } do
		for Limb, Pieces in { Arm = { "UpperArm", "LowerArm", "Hand" }, Leg = { "UpperLeg", "LowerLeg", "Foot" } } do
			Limbs[`{Side} {Limb}`] = Side .. Limb
			for _, Piece in Pieces do
				Limbs[Side .. Piece] = Side .. Limb
				BodyParts[Side .. Piece] = Side .. Piece
			end
		end
	end
	Method("Humanoid", "GetLimb", function(Self, Part)
		if Part.Parent ~= Self.Parent then
			error("Humanoid:GetLimb() failed because the part's parent is not the humanoid's parent", 0)
		end
		return EnumItem("Limb", Part:IsA("BasePart") and Limbs[Part.Name] or "Unknown")
	end)
	Method("Humanoid", "GetBodyPartR15", function(Self, Part)
		local Known = RawGet(Self, "RigType") == Enum.HumanoidRigType.R15 and Part.Parent == Self.Parent and Part:IsA("BasePart")
		return EnumItem("BodyPartR15", Known and BodyParts[Part.Name] or "Unknown")
	end)
end

-- Camera.CameraSubject "cannot be set to nil. Attempting to do so will revert it to its previous value."
ContentSetter("Camera", "CameraSubject", function(Self, Value)
	return if Value == nil then RawGet(Self, "CameraSubject") else Value
end)

-- UserInputService:SetNavigationGamepad "sets whether the specified gamepad can move the GuiObject navigator", IsNavigationGamepad
-- says so, and GetNavigationGamepads lists those "that are connected and enabled for GuiObject navigation". With no gamepad connected
-- Gamepad1 is one already, and one a script sets is listed all the same (Studio 0.751.630, its recording of docs_input_play_1)
do
	local Navigating: { [number]: "set" | "default" } = { [Enum.UserInputType.Gamepad1.Value] = "default" }
	Method("UserInputService", "SetNavigationGamepad", function(_, ...)
		local Gamepad, Enabled = CastAll({ { "UserInputType" }, { "bool" } }, ...)
		Navigating[Gamepad.Value] = if Enabled then "set" else nil
	end)
	Method("UserInputService", "IsNavigationGamepad", function(_, ...)
		return Navigating[CastAll({ { "UserInputType" } }, ...).Value] ~= nil
	end)
	Method("UserInputService", "GetNavigationGamepads", function(Self)
		local Found = {}
		for Number = 1, 8 do
			local Gamepad = (Enum.UserInputType :: any)[`Gamepad{Number}`]
			local Kind = Navigating[Gamepad.Value]
			if Kind == "set" or Kind and Self:GetGamepadConnected(Gamepad) then
				table.insert(Found, Gamepad)
			end
		end
		return Found
	end)
end

-- GamepadService's cursor: EnableGamepadCursor "enables the gamepad cursor if it's currently disabled", DisableGamepadCursor disables
-- it, and GamepadCursorEnabled "maintains the state of the gamepad virtual cursor". Anything but a GuiObject, and one that is in no
-- BasePlayerGui, "errors", and a GuiObject that can't be seen is taken "with warning" (the texts are r-engine's own). The cursor
-- itself is not drawn.
Method("GamepadService", "EnableGamepadCursor", function(Self, Object)
	if Object ~= nil then
		if not Object:IsA("GuiObject") then
			error("GamepadService:EnableGamepadCursor() failed because the argument is not a GuiObject", 0)
		elseif not Object:FindFirstAncestorWhichIsA("BasePlayerGui") then
			error("GamepadService:EnableGamepadCursor() failed because the GuiObject is not in a BasePlayerGui", 0)
		end
		local Seen, At = true, Object
		while Seen and At do
			if At:IsA("GuiObject") then
				Seen = At.Visible
			elseif At:IsA("ScreenGui") then
				Seen = At.Enabled
				break
			elseif At:IsA("BillboardGui") or At:IsA("SurfaceGui") then
				Seen = false
			end
			At = At.Parent
		end
		if not Seen then
			warn("GamepadService:EnableGamepadCursor() was given a GuiObject that is not visible on the screen: the cursor starts at its default position")
		end
	end
	Missing("GamepadService", "EnableGamepadCursor (the cursor is not drawn)")
	RawSet(Self, "GamepadCursorEnabled", true)
end)
Method("GamepadService", "DisableGamepadCursor", function(Self)
	RawSet(Self, "GamepadCursorEnabled", false)
end)

-- HapticEffect's waveform: GetWaveformKeys "only works when Type is HapticEffectType.Custom. Any other type throws HapticEffect.Type is
-- not Custom. A custom effect with no keys set returns an empty array", the keys "sorted by time", and "each call returns a new array"
Method("HapticEffect", "SetWaveformKeys", function(Self, ...)
	local Keys = table.clone((CastAll({ { "Array" } }, ...)))
	for _, Key in Keys do
		if typeof(Key) ~= "FloatCurveKey" then
			error("HapticEffect:SetWaveformKeys() expects an array of FloatCurveKeys", 0)
		end
	end
	local Places = {}
	for Index, Key in Keys do
		Places[Key] = Index
	end
	table.sort(Keys, function(A, B)
		return if A.Time == B.Time then Places[A] < Places[B] else A.Time < B.Time
	end)
	R.Kept(Self, true).Waveform = Keys
end)
Method("HapticEffect", "GetWaveformKeys", function(Self)
	if RawGet(Self, "Type") ~= Enum.HapticEffectType.Custom then
		error("HapticEffect.Type is not Custom", 0)
	end
	return table.clone((R.Kept(Self) or {}).Waveform or {})
end)

-- GuiService:SendNotification and DismissNotification (Roblox's documentation, creator-docs 922ac3d7): SendNotification "returns a
-- unique identifier string for the notification", which DismissNotification takes: "If the notification was created with an
-- OnDismiss callback, that callback is invoked. Returns true when a matching notification is found and dismissed, or false when
-- no active notification has the given notificationId." Roblox's notification is not drawn here (so OnDisplay is never invoked);
-- one that is not a table "could not be queued" and gets the empty string.
do
	local Notifications = {}
	local Sent = 0
	Method("GuiService", "SendNotification", function(_, Info)
		if type(Info) ~= "table" then
			return ""
		end
		Missing("GuiService", "SendNotification (Roblox's notification is not drawn)")
		Sent += 1
		local Id = `notification-{Sent}`
		Notifications[Id] = Info
		return Id
	end)
	Method("GuiService", "DismissNotification", function(_, Id)
		Id = StringParam.Read(Id, 1)
		local Info = Notifications[Id]
		if Info == nil then
			return false
		end
		Notifications[Id] = nil
		local OnDismiss = rawget(Info, "OnDismiss")
		if type(OnDismiss) == "function" then
			task.spawn(OnDismiss)
		end
		return true
	end)
end

-- The legacy Chat's callbacks and event, and TextChatService's messages on a client, as Roblox's reference states them (Chat,
-- TextChatService, TextChannel and TextChatMessage; only DisplaySystemMessage's order of callbacks and events is measured, by
-- studio_text_chat_messages in a Studio 0.751 play test; the errors' words are ours):
-- - InvokeChatCallback "will return the result of the registered function, or raise an error if no function has been registered";
-- - DisplaySystemMessage(message, metadata) makes a TextChatMessage of the channel, unfiltered and unlocalized, with an id of its own;
--   TextChatService's OnIncomingMessage runs first, then the channel's, each one's TextChatMessageProperties merged in; then both
--   MessageReceived events get the result, TextChatService's first (measured; a sent message's are taken to come in the same order);
-- - DisplayBubble fires BubbleDisplayed with the part or character and the bubble's TextChatMessage;
-- - SendAsync: SendingMessage and both OnIncomingMessage callbacks get the message as it is sent, its Status Sending; the server asks
--   its ShouldDeliverCallback for each of the channel's users and sends it to those it answers truthy for, and to the sender
--   "regardless"; then the callbacks run again and both MessageReceived events fire. A user with no TextSource in the channel, or one
--   whose CanSend is false, gets InvalidTextChannelPermissions back; over 200 characters of metadata, a message of empty strings. No
--   text is filtered. A run without a server sends the message to itself.
do
	local Registered = {}
	Method("Chat", "RegisterChatCallback", function(_, Type, Callback)
		Registered[CastEnum("ChatCallbackType", Type, 1)] = Callback
	end)
	Method("Chat", "InvokeChatCallback", function(_, Type, ...)
		local Item = CastEnum("ChatCallbackType", Type, 1)
		local Callback = Registered[Item]
		if Callback == nil then
			if game:GetService("TextChatService").ChatVersion == Enum.ChatVersion.LegacyChatService then return end error(`No function is registered for {Item.Name}`, 0) -- (a client and a server in a legacy-chat place answer nothing: Studio 0.751, studio_services_client and docs_chat)
		end
		return Callback(...)
	end)

	local function NewMessage(Text, Metadata, Channel)
		local Message = Create("TextChatMessage")
		for Name, Value in {
			MessageId = game:GetService("HttpService"):GenerateGUID(false),
			Metadata = Metadata,
			PrefixText = "",
			Status = Enum.TextChatMessageStatus.Success,
			Text = Text,
			Timestamp = DateTime.now(),
			Translation = "",
		} do
			RawSet(Message, Name, Value)
		end
		if Channel then
			RawSet(Message, "TextChannel", Channel)
		end
		return Message
	end
	-- (a callback that yields or fails leaves the message as it is)
	local function Decorate(Receiver, Message)
		local Callback = R.GetCallback(Receiver, "OnIncomingMessage")
		if not Callback then
			return
		end
		local Returned
		task.spawn(function()
			Returned = Callback(Message)
		end)
		if typeof(Returned) ~= "Instance" or not Returned:IsA("TextChatMessageProperties") then
			return
		end
		for _, Name in { "PrefixText", "Text", "Translation" } do
			if Returned[Name] ~= "" then
				RawSet(Message, Name, Returned[Name])
			end
		end
		for _, Class in { "BubbleChatMessageProperties", "ChatWindowMessageProperties" } do
			if Returned:IsA(Class) then
				RawSet(Message, Class, Returned)
			end
		end
	end
	-- A message "about to be displayed" in the chat window (while ChatWindowConfiguration.Enabled) and as its sender's bubble (while
	-- BubbleChatConfiguration.Enabled): OnChatWindowAdded and OnBubbleAdded get it on a client, the properties they return being the
	-- window's and the bubble's alone, which r-engine does not draw
	local function Displayed(Message)
		local TextChatService = game:GetService("TextChatService")
		for Member, Class in { OnChatWindowAdded = "ChatWindowConfiguration", OnBubbleAdded = "BubbleChatConfiguration" } do
			local Callback = R.GetCallback(TextChatService, Member)
			local Configuration = TextChatService:FindFirstChildOfClass(Class)
			if Callback and (Configuration == nil or Configuration.Enabled) and (Member == "OnChatWindowAdded" or Message.TextSource ~= nil) then
				task.spawn(Callback, Message)
			end
		end
	end
	--[[ (a legacy-chat place refuses these calls on a client and a server, after their arguments' cast and before the side's check: Studio 0.751, studio_text_chat_legacy) ]] local function Enabled() if game:GetService("TextChatService").ChatVersion == Enum.ChatVersion.LegacyChatService then error("TextChatService is not enabled. Check TextChatService.ChatVersion and make sure it is not set as ChatVersion.LegacyChatService.", 0) end end local function ClientOnly(Member)
		if game:GetService("RunService"):IsServer() then
			error(`TextChannel:{Member} can only be called on the client.`, 0) -- (DisplaySystemMessage's words: docs_text_channel on a server; SendAsync's are taken to be alike)
		end
	end
	local function Received(Channel, Message)
		R.FireEvent(game:GetService("TextChatService"), "MessageReceived", Message)
		R.FireEvent(Channel, "MessageReceived", Message)
	end
	Method("TextChannel", "DisplaySystemMessage", function(Self, ...)
		local Text, Metadata = CastAll({ { "string" }, { "string", "" } }, ...)
		Enabled() ClientOnly("DisplaySystemMessage")
		local TextChatService = game:GetService("TextChatService")
		local Message = NewMessage(Text, Metadata, Self)
		Decorate(TextChatService, Message)
		Decorate(Self, Message)
		Displayed(Message)
		Received(Self, Message)
		return Message
	end)

	-- The messages this client sent and waits for: the sending thread by the message's id
	local Waiting = {}
	local function UserSource(Channel, UserId)
		for _, Child in Channel:GetChildren() do
			if Child.ClassName == "TextSource" and Child.UserId == UserId then
				return Child
			end
		end
		return nil
	end
	local function UserMessage(Channel, Id, Status, Text, Metadata, UserId, Sent)
		local Message = NewMessage(Text, Metadata, Channel)
		local Player = game:GetService("Players"):GetPlayerByUserId(UserId)
		RawSet(Message, "MessageId", Id)
		RawSet(Message, "Status", Status)
		RawSet(Message, "Timestamp", DateTime.fromUnixTimestampMillis(Sent))
		RawSet(Message, "PrefixText", if Player then Player.DisplayName else "")
		RawSet(Message, "TextSource", UserSource(Channel, UserId))
		return Message
	end
	local function Receive(Channel, Id, Status, Text, Metadata, UserId, Sent)
		local TextChatService = game:GetService("TextChatService")
		local Message = UserMessage(Channel, Id, Status, Text, Metadata, UserId, Sent)
		local LocalPlayer = game:GetService("Players").LocalPlayer
		if Status == Enum.TextChatMessageStatus.Success and LocalPlayer and UserId == LocalPlayer.UserId and Waiting[Id] then
			R.FireEvent(LocalPlayer, "Chatted", Text)
		end
		if Status == Enum.TextChatMessageStatus.Success then
			Decorate(TextChatService, Message)
			Decorate(Channel, Message)
			Displayed(Message)
			Received(Channel, Message)
		end
		local Thread = Waiting[Id]
		if Thread then
			Waiting[Id] = nil
			task.spawn(Thread, Message)
		end
	end
	-- What came of a client's message on the server: its Status, and the players it goes to
	local function Judge(Channel, Player, Id, Text, Metadata, Sent)
		local Source = UserSource(Channel, Player.UserId)
		if not Source or not Source.CanSend then
			return Enum.TextChatMessageStatus.InvalidTextChannelPermissions, { Player }
		end
		local Success = Enum.TextChatMessageStatus.Success
		local Callback = R.GetCallback(Channel, "ShouldDeliverCallback")
		local Message = if Callback then UserMessage(Channel, Id, Success, Text, Metadata, Player.UserId, Sent) else nil
		local Receivers = {}
		for _, Receiver in game:GetService("Players"):GetPlayers() do
			local To = UserSource(Channel, Receiver.UserId)
			if To then
				local Delivered = Callback == nil
				if Callback then
					task.spawn(function()
						Delivered = Callback(Message, To)
					end)
				end
				if Delivered or Receiver == Player then
					table.insert(Receivers, Receiver)
				end
			end
		end
		return Success, Receivers
	end
	-- (a chat message came over a loopback pair's link, loopback/remotes.rs: a client's to its server, after the player, or a
	-- server's to a client)
	R.ChatArrived = function(Channel, ...)
		if not game:GetService("RunService"):IsServer() then
			Receive(Channel, ...)
			return
		end
		local Player, Id, Text, Metadata, Sent = ...
		local Status, Receivers = Judge(Channel, Player, Id, Text, Metadata, Sent)
		-- (Player.Chatted: the sender's, with the text and no recipient, on the server and on the sender's client once its message is
		-- back; an unmodified Studio play test, recording parity-loopback/player_chatted/2026-12-19-104933-b7788c)
		if Status == Enum.TextChatMessageStatus.Success then
			R.FireEvent(Player, "Chatted", Text)
		end
		for _, Receiver in Receivers do
			R.SendChat(Channel, Receiver, Id, Status, Text, Metadata, Player.UserId, Sent)
		end
	end
	Method("TextChannel", "SendAsync", function(Self, ...)
		local Text, Metadata = CastAll({ { "string" }, { "string", "" } }, ...)
		Enabled() ClientOnly("SendAsync")
		if not coroutine.isyieldable() then
			error("thread is not yieldable", 0)
		end
		local TextChatService = game:GetService("TextChatService")
		local Id = game:GetService("HttpService"):GenerateGUID(false)
		local UserId = game:GetService("Players").LocalPlayer.UserId
		local Sent = DateTime.now().UnixTimestampMillis
		if utf8.len(Metadata) == nil or utf8.len(Metadata) > 200 then
			return UserMessage(Self, Id, Enum.TextChatMessageStatus.Unknown, "", "", UserId, Sent)
		end
		local Message = UserMessage(Self, Id, Enum.TextChatMessageStatus.Sending, Text, Metadata, UserId, Sent)
		R.FireEvent(TextChatService, "SendingMessage", Message)
		Decorate(TextChatService, Message)
		Decorate(Self, Message)
		Displayed(Message)
		Waiting[Id] = coroutine.running()
		if R.SendChat then
			R.SendChat(Self, nil, Id, Text, Metadata, Sent)
		else
			Missing("TextChannel", "SendAsync (no server: the message comes back to its sender alone)")
			task.defer(Receive, Self, Id, Enum.TextChatMessageStatus.Success, Text, Metadata, UserId, Sent)
		end
		return coroutine.yield()
	end)
	-- (the page says a LocalScript's, but a Studio 0.751 play test's server runs it and fires BubbleDisplayed with the part and a
	-- TextChatMessage, three sessions of an unmodified Studio and two of our own automation tool's: docs_text_chat_service.luau)
	Method("TextChatService", "DisplayBubble", function(Self, ...)
		local Target, Text = CastAll({ { "Object" }, { "string" } }, ...)
		local Message = NewMessage(Text, "")
		local Callback = R.GetCallback(Self, "OnBubbleAdded")
		if Callback then
			task.spawn(Callback, Message, Target)
		end
		R.FireEvent(Self, "BubbleDisplayed", Target, Message)
		Missing("TextChatService", "DisplayBubble (the bubble is not drawn)")
	end)
end

-- Members as Roblox's reference states them, no recording covering them yet (creator-docs 998990ac)
do
	-- AvatarEditorService:GetAccessoryType: "Enum.AvatarAssetType.HairAccessory maps to Enum.AccessoryType.Hair, and layered-clothing
	-- types such as ShirtAccessory map to Enum.AccessoryType.Shirt"; one that "does not correspond to an accessory ... returns
	-- Enum.AccessoryType.Unknown". Hat, whose name has no "Accessory", is AccessoryType's Hat (own)
	Method("AvatarEditorService", "GetAccessoryType", function(_, ...)
		local Asset = CastAll({ { "AvatarAssetType" } }, ...)
		local Named = if Asset.Name == "Hat" then "Hat" else string.match(Asset.Name, "^(.+)Accessory$")
		for _, Item in Enum.AccessoryType:GetEnumItems() do
			if Item.Name == Named then
				return Item
			end
		end
		return Enum.AccessoryType.Unknown
	end)
	-- "If itemIds contains more than 100 IDs, this method raises an error"
	for _, Name in { "GetBatchItemDetails", "GetBatchItemDetailsAsync" } do
		Method("AvatarEditorService", Name, function(_, ItemIds)
			if type(ItemIds) == "table" and #ItemIds > 100 then
				error(`{Name} takes at most 100 item ids`, 0)
			end
			if not coroutine.isyieldable() then
				error("thread is not yieldable", 0)
			end
			Missing("AvatarEditorService", Name)
			return {}
		end)
	end

	-- BasePart:BindToCollisionSummaries "Throws an error if callback is nil, or if the part is not a descendant of Workspace".
	-- The callback connects to the part's summary signal, which the engine fires once per frame after the simulation steps with
	-- the frame's array (world/physics/summaries.rs); disconnecting it, or destroying the part, ends the subscription
	Method("BasePart", "BindToCollisionSummaries", function(Self, Callback)
		if not Self:IsDescendantOf(workspace) then
			error("BasePart:BindToCollisionSummaries() - part must be in Workspace", 0)
		end
		return R.CollisionSummaries(Self):Connect(Callback)
	end)

	-- AssetService:CreateDecalAsync: "at least one must be provided"; "Asset IDs, URI-based content, and Content.none are not
	-- accepted"; "Unrecognized keys are ignored with a warning"; "the returned decal has no parent"
	local DECAL_MAPS = { NormalMapContent = true, MetalnessMapContent = true, RoughnessMapContent = true }
	Method("AssetService", "CreateDecalAsync", function(_, Maps)
		local Given = {}
		for Key, Map in Maps do
			if Key ~= "TextureContent" and not DECAL_MAPS[Key] then
				warn(`CreateDecalAsync: {tostring(Key)} is not a supported map`)
				continue
			end
			if typeof(Map) ~= "Content" or typeof(Map.Object) ~= "Object" or not Map.Object:IsA("EditableImage") then
				error(`CreateDecalAsync: {Key} must be an EditableImage's Content`, 0)
			end
			Given[Key] = Map
		end
		if next(Given) == nil then
			error("CreateDecalAsync: at least one map must be provided", 0)
		end
		local Decal = Create("Decal")
		for Property, Map in Given do
			if Property == "TextureContent" then
				Decal.TextureContent = Map
				continue
			end
			local Image = Map.Object
			local Data = ImageData(Image)
			local Shown = ImageData(Decal).Shown or {}
			Shown[Property] = Image
			ImageData(Decal).Shown = Shown
			Data.Users = Data.Users or {}
			Data.Users[R.ShowsImage(Decal)] = true
			-- (the image follows its later writes through these: TakeSnapshots)
			RawSet(Decal, Property, (if Data.Source then Content.fromUri(Data.Source) else Snapshot(Image)) or Map, true)
		end
		return Decal
	end)
	-- AssetService:ComposeDecalAsync and GetComposedDecalLayers: at most 8 layers, bottom first, each with a ColorMap; composing clears
	-- the decal's own maps, and setting one clears the composition; a second call while one is pending raises. The layers are kept to be
	-- read, the composed texture is not drawn
	local COMPOSED = { "NormalMapContent", "MetalnessMapContent", "RoughnessMapContent", "EmissiveMaskContent" }
	local LAYER_KEYS = {
		ColorMap = "Content", NormalMap = "Content", MetalnessMap = "Content", RoughnessMap = "Content", EmissiveMap = "Content",
		UVScale = "Vector2", UVOffset = "Vector2",
	}
	local Composing = setmetatable({}, { __mode = "k" })
	Method("AssetService", "ComposeDecalAsync", function(_, Decal, Layers)
		if typeof(Decal) ~= "Instance" or not Decal:IsA("Decal") then
			error("ComposeDecalAsync: decal must be a Decal", 0)
		end
		if #Layers == 0 then error("AssetService:ComposeDecalAsync AssetService:ComposeDecalAsync layer stack does not contain any textures.", 0) end if #Layers > 8 then
			error("ComposeDecalAsync: at most 8 layers can be composed", 0)
		end
		local Kept = {}
		for Index, Layer in Layers do
			local Copy = {}
			for Key, Kind in LAYER_KEYS do
				local Value = if type(Layer) == "table" then Layer[Key] else nil
				if Value ~= nil and typeof(Value) ~= Kind then
					error(`ComposeDecalAsync: {Key} of layer {Index} must be a {Kind}`, 0)
				end
				Copy[Key] = Value
			end
			if Copy.ColorMap == nil then
				error(`ComposeDecalAsync: layer {Index} has no ColorMap`, 0)
			end
			Kept[Index] = Copy
		end
		if not coroutine.isyieldable() then
			error("thread is not yieldable", 0)
		end
		if Composing[Decal] then
			error("ComposeDecalAsync: this decal is being composed already", 0)
		end
		Composing[Decal] = true
		Missing("AssetService", "ComposeDecalAsync (the composed texture is not drawn)")
		task.wait()
		Composing[Decal] = nil
		Decal.TextureContent = Content.none
		for _, Property in COMPOSED do
			Unshow(Decal, Property) RawSet(Decal, Property, Content.none, true) -- (no later write of its image reaches it: not measured)
		end
		Extra(Decal).Composed = Kept
	end)
	local function Uncompose(Self, Value)
		if typeof(Value) == "Content" and Value.SourceType ~= Enum.ContentSourceType.None then
			Extra(Self).Composed = nil
		end
	end
	Method("AssetService", "GetComposedDecalLayers", function(_, Decal) -- (a game script's call is refused first: capabilities.rs MEASURED)
		if typeof(Decal) ~= "Instance" or not Decal:IsA("Decal") then
			error("GetComposedDecalLayers: decal must be a Decal", 0)
		end
		Uncompose(Decal, Decal.TextureContent)
		for _, Property in COMPOSED do
			Uncompose(Decal, R.RawGet(Decal, Property))
		end
		local Layers = {}
		for Index, Layer in Extra(Decal).Composed or {} do
			Layers[Index] = table.clone(Layer)
		end
		return Layers
	end)
	for Property in DECAL_MAPS do
		R.ContentGetter("Decal", Property, function(Self, Value)
			local Image = ShownImage(Self, Property)
			return if Image then Content.fromObject(Image) else Value
		end)
	end

end

-- Player:ClearCharacterAppearance "removes all Accessory, Shirt, Pants, CharacterMesh, and BodyColors ... it also removes
-- the T-Shirt Decal on the player's torso" (Player.yaml)
Method("Player", "ClearCharacterAppearance", function(Self)
	local Character = Self.Character
	if not Character then
		return
	end
	for _, Item in Character:GetChildren() do
		if Item:IsA("Accessory") or Item:IsA("Shirt") or Item:IsA("Pants") or Item:IsA("CharacterMesh") or Item:IsA("BodyColors") or Item:IsA("ShirtGraphic") then
			-- (taken out, not destroyed, and a ShirtGraphic with them: loopback/studio_clear_appearance_items.luau)
			Item.Parent = nil
		end
	end
	local Torso = Character:FindFirstChild("Torso") or Character:FindFirstChild("UpperTorso")
	for _, Item in if Torso then Torso:GetChildren() else {} do
		if Item.ClassName == "Decal" then
			Item:Destroy()
		end
	end
end)

-- CreateEditableImageAsync's content is "stored externally or as an object within the place" (AssetService.yaml): an
-- EditableImage's Content gives a copy of its pixels as they are (its width, height and pixels, else nothing)
R.CopiedImage = function(Source)
	local Object = if typeof(Source) == "Content" then Source.Object else nil
	if not Object or Object.ClassName ~= "EditableImage" then
		return nil
	end
	local Width, Height = ImageSize(Object)
	local Pixels = buffer.create(Width * Height * 4)
	buffer.copy(Pixels, 0, ImagePixels(Object))
	return Width, Height, Pixels
end

-- A touched SpawnLocation's team (services/spawn_teams.rs), as Roblox's reference states it (SpawnLocation.yaml): with
-- AllowTeamChangeOnTouch "the player's TeamColor will be set to SpawnLocation.TeamColor. Player.Neutral will also be set to
-- SpawnLocation.Neutral", not while the spawn's Enabled is false
R.WatchSpawn = function(Spawn)
	local Players = game:GetService("Players")
	Spawn.Touched:Connect(function(Hit)
		if not Spawn.AllowTeamChangeOnTouch or not Spawn.Enabled then
			return
		end
		local Model = Hit:FindFirstAncestorOfClass("Model")
		local Player = Model and Players:GetPlayerFromCharacter(Model)
		if Player then
			Player.TeamColor = Spawn.TeamColor
			Player.Neutral = Spawn.Neutral
		end
	end)
end

-- A TextChannel's users, which a server's scripts give it (TextChannel.yaml): AddUserAsync returns "TextSource and true if a new
-- TextSource is created for the user, TextSource and false if there is an existing TextSource, or nil and false if the user ... is
-- not in this server"; SetDirectChatRequester sets DirectChatRequester, and adds the requester to a channel in TextChatService that
-- has no TextSource yet. The errors' words are ours.
do
	local function ServerOnly(Member)
		if not game:GetService("RunService"):IsServer() then
			error(`{Member} can only be called from the server`, 0)
		end
	end
	local function AddUser(Channel, UserId)
		local Player = game:GetService("Players"):GetPlayerByUserId(UserId)
		if not Player then
			return nil, false
		end
		for _, Child in Channel:GetChildren() do
			if Child.ClassName == "TextSource" and Child.UserId == UserId then
				return Child, false
			end
		end
		local Source = Create("TextSource")
		Source.Name = Player.Name
		RawSet(Source, "UserId", UserId)
		-- ("If false, user can only read messages": a user a script adds chats until a script takes that away)
		RawSet(Source, "CanSend", true)
		R.SetParent(Source, Channel)
		return Source, true
	end
	Method("TextChannel", "AddUserAsync", function(Self, User)
		local UserId = R.UserArgument(User, 1)
		if not game:GetService("RunService"):IsServer() and game:GetService("TextChatService").ChatVersion == Enum.ChatVersion.LegacyChatService then error("TextChatService is not enabled. Check TextChatService.ChatVersion and make sure it is not set as ChatVersion.LegacyChatService.", 0) end ServerOnly("AddUserAsync") -- (a client in a legacy-chat place: Studio 0.751, studio_services_client)
		return AddUser(Self, UserId)
	end)
	Method("TextChannel", "SetDirectChatRequester", function(Self, Requester)
		if not game:GetService("RunService"):IsServer() then error("TextChannel:SetDirectChatRequester can only be called on the server", 0) end -- (Studio 0.751's words on a client: studio_services_client)
		RawSet(Self, "DirectChatRequester", Requester)
		if Requester and Self.Parent == game:GetService("TextChatService") and not Self:FindFirstChildOfClass("TextSource") then
			AddUser(Self, Requester.UserId)
		end
	end)
end

-- Selection's list, for a plugin's code (a game script is refused first: lua/method_capabilities.rs), as Roblox's documentation states
-- it: Set replaces it, Add and Remove leave out what is in it or not in it already, Get returns "an array of currently selected
-- Instances", and SelectionChanged fires "unless the new selection set is identical to the previous selection"
do
	local Selected = {}
	local function Change(Self, List)
		local Same = #List == #Selected
		for _, Item in List do
			Same = Same and table.find(Selected, Item) ~= nil
		end
		Selected = List
		if not Same then
			R.FireEvent(Self, "SelectionChanged")
		end
	end
	local function With(List, More)
		for _, Item in More do
			if not table.find(List, Item) then
				table.insert(List, Item)
			end
		end
		return List
	end
	-- (the list argument, cast as any list of instances is: lua/arguments.rs Objects)
	local function Listed(Items)
		if Items == nil then
			error("Argument 1 missing or nil", 0)
		elseif type(Items) ~= "table" then
			error("Unable to cast value to Objects", 0)
		end
		return Items
	end
	Method("Selection", "Get", function()
		return table.clone(Selected)
	end)
	Method("Selection", "Set", function(Self, Items)
		Change(Self, With({}, Listed(Items)))
	end)
	Method("Selection", "Add", function(Self, Items)
		Change(Self, With(table.clone(Selected), Listed(Items)))
	end)
	Method("Selection", "Remove", function(Self, Items)
		Listed(Items)
		local Kept = {}
		for _, Item in Selected do
			if not table.find(Items, Item) then
				table.insert(Kept, Item)
			end
		end
		Change(Self, Kept)
	end)
end
-- The clips a script makes of an animated image's frames (AnimationClipProvider): Studio 0.751 has the feature off, and the first call
-- raises "AnimatedImage is not enabled" (no position), on a play test's client and its server (docs_animated_image_clips.luau, recordings
-- parity/docs_animated_image_clips/2026-12-18-203150-f4644a and parity-server/docs_animated_image_clips/2026-12-18-091550-dd3e76)
for _, Name in { "AddAnimatedImageClipAsync", "GetAnimatedImageClipsAsync", "GetAnimatedImageClipFramesAsync", "GetAnimatedImageClipsChangedSignal", "GetAnimatedImageFrameIndexAtTimeAsync" } do
	Method("AnimationClipProvider", Name, function()
		error("AnimatedImage is not enabled", 0)
	end)
end
-- (whom the web counts as having played is a profile's to say, profile.luau: "If no friends have played this game, the method returns
-- an empty array", Roblox's documentation)
Method("Player", "GetFriendsWhoPlayedAsync", function()
	Missing("Player", "GetFriendsWhoPlayedAsync") return {}
end)
-- PluginManager().CreatePlugin: "Creates a new Plugin object and returns it."
Method("PluginManager", "CreatePlugin", function()
	return Create("Plugin")
end)
-- DragDetectors (the DragDetector page, the DragDetectorDragStyle and DragDetectorResponseStyle enums, and the guide
-- create.roblox.com/docs/ui/3D-drag-detectors). world/interact.rs says what the player's mouse does (R.DragStep: "start", "move", "end");
-- here is what that moves:
-- - The motion runs along Axis or in the plane perpendicular to it, "relative to the reference frame": the ReferenceInstance's pivot or
--   WorldCFrame; with none, "in the direction of (or in the plane perpendicular to) the DragDetector.Axis property in world space".
-- - "In any dimension, if [MaxDragTranslation] is greater than MinDragTranslation, translation will be clamped within that range", in
--   the reference frame; without one "each drag of the object will reset its limits to its own current world space position".
-- - The constraint functions take the "proposed motion" and return "modified or unmodified motion. Both the input and output are
--   expressed relative to the reference frame", "called in order by priority, passing the results along in a chain".
-- - ResponseStyle: "the position/orientation of an anchored object will be updated to exactly reflect the proposed motion", an unanchored
--   one under Geometric "will be anchored at the start of the drag and restored to unanchored upon drag release", and under Custom
--   "will not move at all, but DragFrame will still be updated".
-- r-engine's own choices: limits apply before the constraint functions; a plane or an axis the cursor's ray runs along keeps the last
-- motion; hitFrame is the point hit, unturned; DragContinue fires for a frame in which the cursor's ray or the modifier changed.
-- Left open, so each reports itself: RotateTrackball, the forces that pull an unanchored object under Physical, and a drag a loopback
-- client's server should answer (RunLocally off).
do
	local Kept = setmetatable({}, { __mode = "k" })
	local function Of(Detector)
		local Found = Kept[Detector]
		if not Found then
			Found = { Constraints = {} }
			Kept[Detector] = Found
		end
		return Found
	end

	local function Reference(Detector)
		local Instance_ = Detector.ReferenceInstance
		if Instance_ and Instance_:IsA("PVInstance") then
			return Instance_:GetPivot()
		elseif Instance_ and Instance_:IsA("Attachment") then
			return Instance_.WorldCFrame
		end
		return nil
	end
	Method("DragDetector", "GetReferenceFrame", function(Self)
		local Parent = Self.Parent
		return Reference(Self) or if Parent and Parent:IsA("PVInstance") then Parent:GetPivot() else CFrame.identity
	end)
	-- WorldAxis and WorldSecondaryAxis: "The Axis expressed in world space" and the SecondaryAxis; a write turns them back
	for World, Own in { WorldAxis = "Axis", WorldSecondaryAxis = "SecondaryAxis" } do
		local function Turn(Self)
			local Frame = Reference(Self)
			return if Frame then Frame.Rotation else CFrame.identity
		end
		Getter("DragDetector", World, function(Self)
			return Turn(Self):VectorToWorldSpace(Self[Own])
		end)
		ContentSetter("DragDetector", World, function(Self, Value)
			Self[Own] = Turn(Self):VectorToObjectSpace(Value)
			return Value
		end)
	end
	-- (a function argument as a client casts it: tools/parity/probes/argument_checks_members.luau)
	Method("DragDetector", "SetDragStyleFunction", function(Self, Function)
		Of(Self).Style = Cast.Function(Function, 1)
	end)
	Method("DragDetector", "SetPermissionPolicyFunction", function(Self, Function)
		Of(Self).Permission = Cast.Function(Function, 1)
	end)
	Method("DragDetector", "AddConstraintFunction", function(Self, Priority, Function)
		Cast.Function(Function, 2)
		-- (a connection of its own to a signal nothing fires: Disconnect takes the function out of the chain)
		local Constraints = Of(Self).Constraints
		local Connection = R.Connection()
		local At = #Constraints + 1
		while At > 1 and Constraints[At - 1].Priority > Priority do
			At -= 1
		end
		table.insert(Constraints, At, { Priority = Priority, Function = Function, Connection = Connection })
		return Connection
	end)

	local Drag = nil :: any

	-- Where a ray meets the plane through `Point` with `Normal`; nil when it runs along it or away from it
	local function OnPlane(Ray_, Point, Normal)
		local Slope = Ray_.Direction:Dot(Normal)
		if math.abs(Slope) < 1e-4 then
			return nil
		end
		local Far = (Point - Ray_.Origin):Dot(Normal) / Slope
		return if Far > 0 then Ray_.Origin + Ray_.Direction * Far else nil
	end

	-- How far along the line through `Point` towards the unit `Axis` the ray passes it closest
	local function AlongLine(Ray_, Point, Axis)
		local Between = Point - Ray_.Origin
		local Cosine = Ray_.Direction:Dot(Axis)
		local Apart = 1 - Cosine * Cosine
		if Apart < 1e-6 then
			return nil
		end
		return (Cosine * Ray_.Direction:Dot(Between) - Axis:Dot(Between)) / Apart
	end

	-- The drag starts over from where the object and the cursor are now
	local function Anchor(Ray_, Grab, Modified)
		local Detector = Drag.Detector
		Drag.Grab = Grab
		Drag.From = Drag.Object:GetPivot()
		Drag.Axis = ((if Drag.Frame then Drag.Frame.Rotation else CFrame.identity) * Detector.Axis).Unit
		Drag.Modified = Modified
		Drag.Ray = Ray_
	end

	local function Style(Detector, Modified)
		local Name = Detector.DragStyle.Name
		if Name == "BestForDevice" then
			Name = if Drag.Touch then "TranslatePlane" else "TranslatePlaneOrLine"
		end
		if Name == "TranslatePlaneOrLine" then
			return if Modified then "TranslateLine" else "TranslatePlane"
		elseif Name == "TranslateLineOrPlane" then
			return if Modified then "TranslatePlane" else "TranslateLine"
		end
		return Name
	end

	local function Clamped(Detector, Motion)
		local Low, High, At = Detector.MinDragTranslation, Detector.MaxDragTranslation, Motion.Position
		local function Limit(Name)
			return if High[Name] > Low[Name] then math.clamp(At[Name], Low[Name], High[Name]) else At[Name]
		end
		return CFrame.new(Limit("X"), Limit("Y"), Limit("Z")) * Motion.Rotation
	end

	-- The pivot the cursor's ray asks for, in the world; nil leaves the object where it is
	local function Proposed(Detector, Ray_, View, Modified)
		local Name, From, Grab, Axis = Style(Detector, Modified), Drag.From, Drag.Grab, Drag.Axis
		if Name == "Scriptable" then
			local Function = Of(Detector).Style
			local Ok, Answer = pcall(Function or function() end, Ray_)
			if not Ok then
				R.ScriptError(Answer)
			end
			return if Ok and typeof(Answer) == "CFrame" then Answer else nil
		elseif Name == "TranslateLine" then
			local Far = AlongLine(Ray_, Grab, Axis)
			return Far and From + Axis * Far
		elseif Name == "TranslatePlane" then
			local Hit = OnPlane(Ray_, Grab, Axis)
			return Hit and From + (Hit - Grab)
		elseif Name == "TranslateViewPlane" then
			-- ("the plane is constantly updated, even while dragging, and will always face the camera's current view")
			local At = Drag.At or Grab
			local Hit = OnPlane(Ray_, At, View.LookVector)
			Drag.At = Hit or At
			return Hit and From + (Hit - Grab)
		elseif Name == "RotateAxis" then
			local Hit = OnPlane(Ray_, Grab, Axis)
			local Centre = From.Position + Axis * (Grab - From.Position):Dot(Axis)
			local Old, New = Grab - Centre, Hit and Hit - Centre
			if not New or Old.Magnitude < 1e-3 or New.Magnitude < 1e-3 then
				return nil
			end
			local Angle = math.atan2(Axis:Dot(Old:Cross(New)), Old:Dot(New))
			local Low, High = math.rad(Detector.MinDragAngle), math.rad(Detector.MaxDragAngle)
			if High > Low then
				-- (the angle the object has turned about the axis from its reference frame, then kept to the limits)
				local Turn, Angle0 = (if Drag.Frame then Drag.Frame:ToObjectSpace(From) else CFrame.identity), 0
				local TurnAxis, TurnAngle = Turn:ToAxisAngle()
				if Drag.Frame then
					Angle0 = TurnAngle * math.sign(TurnAxis:Dot(Detector.Axis))
				end
				Angle = math.clamp(Angle0 + Angle, Low, High) - Angle0
			end
			return CFrame.fromAxisAngle(Axis, Angle) * From.Rotation + From.Position
		end
		Missing("DragDetector", `DragStyle ({Name})`)
		return nil
	end

	local function Follow(Ray_, View, Modified)
		local Detector, Object = Drag.Detector, Drag.Object
		if Modified ~= Drag.Modified then
			local Grab = OnPlane(Ray_, Drag.Grab + (Object:GetPivot().Position - Drag.From.Position), View.LookVector)
			Anchor(Ray_, Grab or Drag.Grab, Modified)
		end
		local Want = Proposed(Detector, Ray_, View, Modified)
		if not Want then
			return
		end
		local Frame = Drag.Frame or Drag.Start
		local Motion = Frame:ToObjectSpace(Want)
		if Detector.DragStyle ~= Enum.DragDetectorDragStyle.Scriptable then
			Motion = Clamped(Detector, Motion)
		end
		for _, Constraint in table.clone(Of(Detector).Constraints) do
			if Constraint.Connection.Connected then
				local Ok, Answer = pcall(Constraint.Function, Motion)
				if not Ok then
					R.ScriptError(Answer)
				elseif typeof(Answer) == "CFrame" then
					Motion = Answer
				end
			end
		end
		Detector.DragFrame = Motion
		if Drag.Moves then
			Object:PivotTo(Frame * Motion)
		end
	end

	local function Allowed(Detector, Player, Part)
		local Policy = Detector.PermissionPolicy
		if Policy == Enum.DragDetectorPermissionPolicy.Nobody then
			return false
		elseif Policy == Enum.DragDetectorPermissionPolicy.Everybody then
			return true
		end
		-- ("failure to register a function or returning an invalid result will prevent all players from dragging")
		local Function = Of(Detector).Permission
		if not Function then
			return false
		end
		local Ok, Answer = pcall(Function, Player, Part)
		if not Ok then
			R.ScriptError(Answer)
		end
		return Ok and Answer == true
	end

	local function Finish(Player)
		local Ended = Drag
		Drag = nil
		if Ended.Freed and Ended.Freed.Parent then
			Ended.Freed.Anchored = false
		end
		if Ended.Detector.Parent then
			R.FireEvent(Ended.Detector, "DragEnd", Player)
		end
	end

	-- What the mouse did this frame: { Kind, Detector, Part, Ray, Hit, View, Modified, Touch } each
	R.DragStep = function(Acts)
		local Player = LocalPlayer()
		for _, Act in Acts do
			local Kind, Ray_, View, Modified = Act.Kind, Ray.new(Act.Origin, Act.Direction), workspace.CurrentCamera.CFrame, Act.Modified
			if Kind == "start" then
				local Detector = Act.Detector
				local Object = Detector.Parent
				if Drag or not (Object and Object:IsA("PVInstance")) or not Allowed(Detector, Player, Act.Part) then
					continue
				end
				if not Detector.RunLocally and R.InLoopback() then
					Missing("DragDetector", "RunLocally (a drag its server answers)")
				end
				Drag = { Detector = Detector, Object = Object, Frame = Reference(Detector), Start = Object:GetPivot(), Touch = Act.Touch } :: any
				Anchor(Ray_, Act.Hit, Modified)
				local Root = if Object:IsA("BasePart") then Object else Object.PrimaryPart or Object:FindFirstChildWhichIsA("BasePart", true)
				local Custom = Detector.ResponseStyle == Enum.DragDetectorResponseStyle.Custom
				local Fixed = Root ~= nil and Root:IsGrounded()
				Drag.Moves = not Custom and (Fixed or Detector.ResponseStyle == Enum.DragDetectorResponseStyle.Geometric)
				if not Custom and not Fixed then
					if Drag.Moves and Root then
						Root.Anchored = true
						Drag.Freed = Root
					else
						Missing("DragDetector", "ResponseStyle (Physical on an unanchored object)")
					end
				end
				Detector.DragFrame = (Drag.Frame or Drag.Start):ToObjectSpace(Drag.Start)
				R.FireEvent(Detector, "DragStart", Player, Ray_, View, CFrame.new(Act.Hit), Act.Part, nil, Modified)
			elseif Drag and not (Drag.Detector.Parent and Drag.Detector.Enabled) then
				Finish(Player)
			elseif Drag and Kind == "move" then
				Follow(Ray_, View, Modified)
				Drag.Ray = Ray_
				R.FireEvent(Drag.Detector, "DragContinue", Player, Ray_, View, nil, Modified)
			elseif Drag and Kind == "end" then
				Finish(Player)
			end
		end
		return Drag ~= nil
	end

	Method("DragDetector", "RestartDrag", function(Self)
		if Drag and Drag.Detector == Self then
			local Moved = Drag.Object:GetPivot().Position - Drag.From.Position
			Drag.Frame = Reference(Self)
			Anchor(Drag.Ray, Drag.Grab + Moved, Drag.Modified)
		end
	end)
end


-- HapticService:SetMotor "Sets the vibration intensity of the specified inputType and vibrationMotor", "Only uses the first value in the
-- tuple, which should be a number"; GetMotor answers it, and "will not return anything if HapticService:SetMotor() has not been called
-- prior"
if R.Side == "client" then
	local Motors = {}
	Method("HapticService", "SetMotor", function(_, ...)
		local Input, Motor = CastAll({ { "UserInputType" }, { "VibrationMotor" } }, ...)
		local Set = Motors[Input.Value] or {}
		Motors[Input.Value] = Set
		-- (a gamepad that is not connected keeps 0: Studio 0.751.630, its recording of docs_input_play_2)
		local Pad = Input.Name:sub(1, 7) == "Gamepad"
		Set[Motor.Value] = if Pad and not game:GetService("UserInputService"):GetGamepadConnected(Input) then 0 else (select(3, ...))
	end)
	Method("HapticService", "GetMotor", function(_, ...)
		local Input, Motor = CastAll({ { "UserInputType" }, { "VibrationMotor" } }, ...)
		local Set = Motors[Input.Value]
		if Set and Set[Motor.Value] ~= nil then
			return Set[Motor.Value]
		end
		return
	end)
end

-- HttpService:CreateWebStreamClient's options are checked after its arguments are cast (lua/arguments.rs CHECKED_EMULATED), on a client and a server alike, as a Studio
-- play test refused them (0.751.0.7511587, tools/parity/probes/studio_close_web_stream.luau, recording
-- parity/studio_close_web_stream/2026-12-19-172425-6f2388): an empty table raises "Invalid request options", one with no Url
-- "Invalid request options, Url is empty". A stream to a URL is not emulated: the call reports itself (Missing) and answers nil.
Method("HttpService", "CreateWebStreamClient", function(_, _, Options)
	if next(Options) == nil then
		error("Invalid request options", 0)
	end
	if Options.Url == nil then
		error("Invalid request options, Url is empty", 0)
	end
	Missing("HttpService", "CreateWebStreamClient")
	return nil
end)

-- HttpService:GetSecret on a client: the secrets store is "only available to live servers", and "You receive an identical error if you
-- try to access secrets from a client script" (create.roblox.com/docs/cloud-services/secrets: `Can't find secret with given key`;
-- a server's: lua/server.luau). Its argument is checked first, as on a server (lua/arguments.rs).
if R.Side == "client" then
	Method("HttpService", "GetSecret", function()
		error("Can't find secret with given key", 0)
	end)
end

-- VRService, on a client ("This method will only work when used in a LocalScript"): SetTouchpadMode "sets the mode of the specified
-- VRTouchpad to the specified VRTouchpadMode", GetTouchpadMode answers it (the default, Touch, is the enum's first item: the reference
-- names none), TouchpadModeChanged "Fires if the VRTouchpadMode of a VRTouchpad is changed" with both; RequestNavigation "requests
-- navigation to the specified CFrame", which NavigationRequested hears "with a CFrame coordinate and the specified UserCFrame"
if R.Side == "client" then
	local Modes = {}
	local function ModeOf(Pad)
		return Modes[Pad.Value] or Enum.VRTouchpadMode.Touch
	end
	Method("VRService", "GetTouchpadMode", function(_, ...)
		return ModeOf((CastAll({ { "VRTouchpad" } }, ...)))
	end)
	Method("VRService", "SetTouchpadMode", function(Self, ...)
		local Pad, Mode = CastAll({ { "VRTouchpad" }, { "VRTouchpadMode" } }, ...)
		if ModeOf(Pad) ~= Mode then
			Modes[Pad.Value] = Mode
			R.FireEvent(Self, "TouchpadModeChanged", Pad, Mode)
		end
	end)
	Method("VRService", "RequestNavigation", function(Self, To, From)
		From = CastEnum("UserCFrame", From, 2)
		if To == nil then
			error("Argument 1 missing or nil", 0)
		end
		R.FireEvent(Self, "NavigationRequested", To, From)
	end)
end

-- Humanoid:PlayEmoteAsync: "If the emote could not be played because the emoteName is not found in the HumanoidDescription, this method
-- will give an error" (its text is r-engine's own); PlayEmote, which it supersedes, errors so too. Playing one is not emulated: it
-- reports itself.
for _, Name in { "PlayEmoteAsync", "PlayEmote" } do
	Method("Humanoid", Name, function(Self, Emote)
		Emote = StringParam.Read(Emote, 1)
		local Description = Self:FindFirstChildOfClass("HumanoidDescription")
		if not (Description and Description:GetEmotes()[Emote]) then
			error(`Humanoid:{Name}() failed because {Emote} is not an emote of the HumanoidDescription`, 0)
		end
		Missing("Humanoid", Name)
		return false
	end)
end

-- Humanoid:ReplaceBodyPartR15: "Dynamically replaces a R15/Rthro limb part in a Humanoid with a different part", "which will be parented
-- to the character"; it "returns false if the specified body part could not be found in the character", "Unknown will fail", and "The
-- name of the part passed in should match with the name of the BodyPartR15 Enum passed in". The joints of the old part go to the new
-- one, at the new one's own rig attachments, and the old part is destroyed: r-engine's own choice where the reference is silent. The
-- body's scales size the new part (rigs.luau SizeReplaced).
Method("Humanoid", "ReplaceBodyPartR15", function(Self, BodyPart, Part)
	if Part == nil then
		error("Argument 2 missing or nil", 0)
	end
	Cast.Object(Part)
	BodyPart = CastEnum("BodyPartR15", BodyPart, 1)
	local Model = Self.Parent
	local Name = if BodyPart.Name == "RootPart" then "HumanoidRootPart" else BodyPart.Name
	local Old = Model and Model:FindFirstChild(Name)
	if RawGet(Self, "RigType") ~= Enum.HumanoidRigType.R15 or BodyPart == Enum.BodyPartR15.Unknown or Part.Name ~= Name
		or not (Old and Old:IsA("BasePart")) or Old == Part
	then
		return false
	end
	Part.CFrame = Old.CFrame
	Part.Parent = Model
	local Rigs = R.Rigs()
	local AdjustHeight = Rigs.SizeReplaced(Self, Part, Old)
	for _, Joint in Model:GetDescendants() do
		if Joint:IsA("AnimationConstraint") then
			-- (an upgraded rig's joint: from the old part's attachment to the new one's of that name)
			for _, Side in { "Attachment0", "Attachment1" } do
				local From = (Joint :: any)[Side]
				local At = From and From.Parent == Old and Part:FindFirstChild(From.Name)
				if At and At:IsA("Attachment") then
					(Joint :: any)[Side] = At
				end
			end
			if Joint.Parent == Old then
				Joint.Parent = Part
			end
			continue
		elseif not Joint:IsA("JointInstance") then
			continue
		end
		for Side, Offset in { Part0 = "C0", Part1 = "C1" } do
			if (Joint :: any)[Side] == Old then
				local At = Part:FindFirstChild(Joint.Name .. "RigAttachment")
				if At and At:IsA("Attachment") then
					(Joint :: any)[Offset] = At.CFrame
				end
				(Joint :: any)[Side] = Part
			end
		end
		if Joint.Parent == Old then
			Joint.Parent = Part
		end
	end
	if Model.PrimaryPart == Old then
		Model.PrimaryPart = Part
	end
	Old:Destroy()
	if AdjustHeight then Rigs.ChangeHeight(Self, false, true) end
	return true
end)

-- Humanoid:BuildRigFromAttachments: "Starting from the humanoid's RootPart, this method collects all Attachments parented in the
-- current part whose name ends with RigAttachment. It then searches for a matching attachment in the character that shares the same name
-- as the attachment. Using those two attachments, a Motor6D joint is generated based on the parts associated with the two attachments
-- and the CFrame of the attachments." Part0 is the part nearer the root; the joint has the attachments' name without RigAttachment and
-- goes into Part1, as the parts of a default R15 character hold theirs. A pair that is joined already keeps its joint. The standing
-- height is rigs.luau's.
do
	local Suffix = "RigAttachment"
	local function Join(Model, Part, Seen)
		Seen[Part] = true
		for _, From in Part:GetChildren() do
			if not From:IsA("Attachment") or From.Name:sub(-#Suffix) ~= Suffix then
				continue
			end
			for _, Other in Model:GetChildren() do
				local To = Other:IsA("BasePart") and not Seen[Other] and Other:FindFirstChild(From.Name)
				if not (To and To:IsA("Attachment")) then
					continue
				end
				local Joined = false
				for _, Joint in Model:GetDescendants() do
					if Joint:IsA("JointInstance") or Joint:IsA("Constraint") then
						local A, B = nil, nil
						if Joint:IsA("JointInstance") then
							A, B = Joint.Part0, Joint.Part1
						else
							A, B = Joint.Attachment0 and Joint.Attachment0.Parent, Joint.Attachment1 and Joint.Attachment1.Parent
						end
						Joined = Joined or (A == Part and B == Other) or (A == Other and B == Part)
					end
				end
				if not Joined then
					local Joint = Instance.new("Motor6D")
					Joint.Name = From.Name:sub(1, -#Suffix - 1)
					Joint.C0, Joint.C1 = From.CFrame, To.CFrame
					Joint.Part0, Joint.Part1 = Part, Other
					Joint.Parent = Other
				end
				Join(Model, Other, Seen)
			end
		end
	end
	local Standing = R.HumanoidPhysics
	Method("Humanoid", "BuildRigFromAttachments", function(Self)
		local Root = Self.RootPart
		if Self.Parent and Root then
			Join(Self.Parent, Root, {})
		end
		if Standing then
			R.Rigs().RebuildStandingHeight(Self)
		else
			Missing("Humanoid", "BuildRigFromAttachments")
		end
	end)
end

-- DragDetector.Orientation, Axis and SecondaryAxis are one rotation, as an Attachment's: "Changing this value automatically updates
-- Axis and vice versa", SecondaryAxis "relates to orientation using the same paradigm as Attachments". Axis is its X axis and
-- SecondaryAxis its Y axis (Studio 0.751.630, the recording docs_input_play_1; the Orientation entry calls the Axis "this reoriented
-- Y axis"). The three are written as an Attachment's (world/frame.rs with_axis, square_to, attachment_store: Studio 0.751,
-- tools/parity/probes/studio_property_corners.luau): an axis is kept one long, a written Axis turns the SecondaryAxis square to it, a
-- written SecondaryAxis is made square to the Axis, and one too short or along the other leaves both.
do
	local Short, Pi = Vector3.new(1e-4).X, Vector3.new(math.pi).X
	-- (a number in the single precision each step keeps)
	local function Single(Number)
		return Vector3.new(Number).X
	end
	local function Unit(Vector)
		local Square = Vector:Dot(Vector)
		return if Square > 0 then Vector * Single(1 / Single(math.sqrt(Square))) else Vector
	end
	local function Twice(Vector)
		return Unit(Unit(Vector))
	end
	-- (a new axis, made one long, within the square root of 1e-5 of the held one is no change: 0.00316 off leaves both axes as they
	-- were and 0.00317 is taken, so an Orientation of 0, 0, 90 keeps the Axis of a new one at 0, 1, 0: recordings
	-- automation/client/rui_layout_turned/2026-12-28-182004-34410d and rui_layout_turned2/2026-12-28-182159-7d6318)
	local function Same(New, Held)
		local Off = New - Held
		local Square = Off:Dot(Off)
		return Square <= 1e-5 * (1 + Square)
	end
	local function WithAxis(X, Y, Value)
		if Value.Magnitude < Short then
			return X, Y
		end
		local New = Twice(Value)
		if Same(New, X) then
			return X, Y
		end
		if New:Cross(Y).Magnitude < Short then
			local About = X:Cross(New)
			return New, Twice(X:Cross(Y):Cross(New) + About * (About:Dot(Y) * Single(1 - X:Dot(New))) + Vector3.zero)
		end
		return New, Twice(Y - New * New:Dot(Y))
	end
	local function WithSecondary(X, Y, Value)
		if X:Cross(Value).Magnitude < Short then
			return X, Y
		end
		local New = Twice(Value - X * X:Dot(Value))
		return X, if Same(New, Y) then Y else New
	end
	local function FrameOf(Angles)
		local function Radians(Angle)
			return Single(Single(Angle * Pi) / 180)
		end
		return CFrame.fromEulerAnglesYXZ(Radians(Angles.X), Radians(Angles.Y), Radians(Angles.Z)) :: any
	end
	-- (stores the frame of the two axes, all but the property written, whose value it gives back)
	local function Store(Self, X, Y, Written)
		local function Degrees(Angle)
			return Single(Single(Angle * 180) / Pi)
		end
		local A, B, C = CFrame.fromMatrix(Vector3.zero, X, Y, X:Cross(Y)):ToEulerAnglesYXZ()
		local Now = { Orientation = Vector3.new(Degrees(A), Degrees(B), Degrees(C)), Axis = X, SecondaryAxis = Y }
		for Name, Value in Now do
			if Name ~= Written and RawGet(Self, Name) ~= Value then
				RawSet(Self, Name, Value)
			end
		end
		return (Now :: any)[Written]
	end
	-- (a place file keeps the Orientation alone: an axis that no longer fits it is read from it; two axes near one line are up to
	-- 1e-4 out of square, which no Orientation says)
	for Name, Vector in { Axis = "XVector", SecondaryAxis = "YVector" } do
		Getter("DragDetector", Name, function(Self)
			local Kept, Fits = RawGet(Self, Name), FrameOf(Self.Orientation)[Vector]
			return if Kept and (Kept.X + Kept.Y + Kept.Z ~= Kept.X + Kept.Y + Kept.Z or Kept:FuzzyEq(Fits, 3e-4)) then Kept else Fits
		end)
	end
	for Name, With in { Axis = WithAxis, SecondaryAxis = WithSecondary } do
		ContentSetter("DragDetector", Name, function(Self, Value)
			local X, Y = With(Self.Axis, Self.SecondaryAxis, Value)
			return Store(Self, X, Y, Name)
		end)
	end
	ContentSetter("DragDetector", "Orientation", function(Self, Value)
		local Frame = FrameOf(Value)
		local X, Y = WithAxis(Self.Axis, Self.SecondaryAxis, Frame.XVector)
		X, Y = WithSecondary(X, Y, Frame.YVector)
		return Store(Self, X, Y, "Orientation")
	end)
end

-- Mouse.Icon and UserInputService.MouseIcon: a write of the mouse's Icon is the service's MouseIcon too, and a write of the service's
-- leaves the mouse's as it was (Studio 0.751.630, the recording docs_input_play_3)
ContentSetter("Mouse", "Icon", function(_, Value)
	game:GetService("UserInputService").MouseIcon = Value
	return Value
end)

-- Players:SetChatStyle (plugin security) sets the two chat properties: Classic the classic one alone, Bubble the bubble one alone,
-- ClassicAndBubble both; a place starts with the classic one (a Studio 0.751 play test, recording parity/studio_chat_styles)
local ChatStyles = { Classic = { true, false }, Bubble = { false, true }, ClassicAndBubble = { true, true } }
local ChatStyle = ChatStyles.Classic
Method("Players", "SetChatStyle", function(_, Style)
	ChatStyle = ChatStyles[if typeof(Style) == "EnumItem" then Style.Name else "Classic"] or ChatStyle
end)
Getter("Players", "ClassicChat", function()
	return ChatStyle[1]
end)
Getter("Players", "BubbleChat", function()
	return ChatStyle[2]
end)

-- Player:LoadCharacterWithAvatarRulesAsync: "It can only be called from the server." (Player's reference page; a server loads, server.luau)
Method("Player", "LoadCharacterWithAvatarRulesAsync", function()
	if R.Side == "client" then
		error("LoadCharacterWithAvatarRulesAsync can only be called from the server", 0)
	end
	Missing("Player", "LoadCharacterWithAvatarRulesAsync")
end)

-- Model.WorldPivot while it was never set: the centre of the box of the model's parts, as GetPivot answers without a PrimaryPart
-- (Model's page: "For a newly created Model, its pivot will be treated as the center of the bounding box of its contents until
-- the first time its Model.WorldPivot property is set"; a Studio 0.751 play test reads 10, 4, 0 for a fresh model holding one
-- part there: studio_model_mesh_decal_edges). Every EmissiveStrength holds at least 0 and every EmissiveTint each channel in 0 to 1
-- (the same recording: -3 reads 0, Color3.new(2, -1, 0.5) reads 1, 0, 0.5; studio_emissive_limits, studio_material_variant_limits);
-- a Texture's StudsPerTileU and StudsPerTileV keep what they held when written 0 or less (0 and -2 leave 2). No line above moves.
Getter("Model", "WorldPivot", function(Self)
	local Stored = RawGet(Self, "WorldPivotData", true)
	if not Stored then
		R.ReadPlaces(Self)
	end
	return Stored or PartBounds(Self, R.PivotBasis(Self)) or CFrame.new()
end)
for _, ClassName in { "Decal", "MaterialVariant", "SurfaceAppearance", "TerrainDetail" } do
	ContentSetter(ClassName, "EmissiveStrength", function(_, Value)
		return if type(Value) == "number" and Value < 0 then 0 else Value
	end)
	ContentSetter(ClassName, "EmissiveTint", function(_, Value)
		return if typeof(Value) ~= "Color3" then Value
			else Color3.new(math.clamp(Value.R, 0, 1), math.clamp(Value.G, 0, 1), math.clamp(Value.B, 0, 1))
	end)
end

-- What a Studio 0.751 play test's client answers where nothing else here does (studio_services_client): PromptBulkPurchase with
-- no items raises "MarketplaceService.PromptBulkPurchase: 0 items in order", and GetChatGroupsAsync in a place whose
-- TextChatService.ChatVersion is LegacyChatService raises "TextChatService:GetChatGroupsAsync is disabled.". Every other call
-- (a server's, items given, a TextChatService place's) is answered as before: by a client profile's prompts (prompts.luau, over
-- this) or as a member nothing emulates. Here at the end, so no line above moves.
do
	local BulkBefore = R.Unemulated("MarketplaceService", "PromptBulkPurchase")
	Method("MarketplaceService", "PromptBulkPurchase", function(Self, Player, LineItems, ...)
		if not game:GetService("RunService"):IsServer() and type(LineItems) == "table" and next(LineItems) == nil then
			error("MarketplaceService.PromptBulkPurchase: 0 items in order", 0)
		end
		return BulkBefore(Self, Player, LineItems, ...)
	end)
	local GroupsBefore = R.Unemulated("TextChatService", "GetChatGroupsAsync")
	Method("TextChatService", "GetChatGroupsAsync", function(Self, ...)
		if not game:GetService("RunService"):IsServer() and Self.ChatVersion == Enum.ChatVersion.LegacyChatService then
			error("TextChatService:GetChatGroupsAsync is disabled.", 0)
		end
		return GroupsBefore(Self, ...)
	end)
end


-- MarketplaceService's web methods: the checks a Studio play test's sides make before they ask the web, and which side refuses which
-- call (0.751: tools/parity/probes/studio_web_answers.luau on a client, loopback/studio_web_answers_server.luau on a server). What the
-- web would answer stays the stand-in's (R.Unemulated). Sides' refusals that come before any check are lua/sides.rs's.
do
	local Marketplace = "MarketplaceService"
	local function Before(Name)
		return R.Unemulated(Marketplace, Name)
	end
	local function IsServer()
		return game:GetService("RunService"):IsServer()
	end
	-- the subscription methods: an empty id first, then one that does not start "EXP-" (as PromptSubscriptionPurchase's), then the
	-- side ("Can only call <name> from Script with RunContext = Server")
	local function SubscriptionId(Id)
		if Id == "" then
			error("Missing SubscriptionId", 0)
		elseif string.sub(Id, 1, 4) ~= "EXP-" then
			error("Invalid SubscriptionId", 0)
		end
	end
	for _, Name in { "GetUserSubscriptionDetailsAsync", "GetUserSubscriptionPaymentHistoryAsync" } do
		local Stand = Before(Name)
		Method(Marketplace, Name, function(Self, Player, Id, ...)
			SubscriptionId(Id)
			if not IsServer() then
				error(`Can only call {Name} from Script with RunContext = Server`, 0)
			end
			return Stand(Self, Player, Id, ...)
		end)
	end
	do
		local Stand = Before("GetSubscriptionProductInfoAsync")
		Method(Marketplace, "GetSubscriptionProductInfoAsync", function(Self, Id, ...)
			SubscriptionId(Id)
			return Stand(Self, Id, ...)
		end)
	end
	do
		local Stand = Before("GetUsersPriceLevelsAsync")
		local Prefix = "MarketplaceService:GetUsersPriceLevelsAsync()"
		Method(Marketplace, "GetUsersPriceLevelsAsync", function(Self, UserIds, ...)
			if #UserIds == 0 then
				error(`{Prefix} must have at least one user ID`, 0)
			elseif not IsServer() then
				error(`{Prefix} can only be called on the server`, 0)
			end
			for Index, Id in UserIds do
				if type(Id) ~= "number" then
					-- (the index counts from 0)
					error(`{Prefix}: Expected numeric UserID at index {Index - 1}, received {type(Id)} '{tostring(Id)}'`, 0)
				end
			end
			return Stand(Self, UserIds, ...)
		end)
	end
	-- OpenShop and PromptVIPServerPurchase cast their player as an Object first (none: "Argument 1 missing or nil", a value no
	-- Instance: "Unable to cast value to Object"; nil passes: a 0.747 playing client, tools/parity/probes/argument_checks.luau);
	-- then anything that is no Player makes OpenShop log a warning and open nothing, and PromptVIPServerPurchase raise
	local function PlayerObject(...)
		if select("#", ...) == 0 then
			error("Argument 1 missing or nil", 0)
		end
		local Player = ...
		if Player ~= nil and typeof(Player) ~= "Instance" then
			error("Unable to cast value to Object", 0)
		end
	end
	do
		local Stand = Before("OpenShop")
		Method(Marketplace, "OpenShop", function(Self, ...)
			PlayerObject(...)
			local Player = ...
			if typeof(Player) ~= "Instance" or not Player:IsA("Player") then
				R.LogLine("warn", "MarketplaceService:OpenShop: player is null.", nil)
				return
			end
			return Stand(Self, ...)
		end)
	end
	do
		local Stand = Before("PromptVIPServerPurchase")
		Method(Marketplace, "PromptVIPServerPurchase", function(Self, ...)
			PlayerObject(...)
			local Player = ...
			if typeof(Player) ~= "Instance" or not Player:IsA("Player") then
				error("MarketplaceService:PromptVIPServerPurchase(): player should be of type Player.", 0)
			end
			return Stand(Self, ...)
		end)
	end
	local function Supported(Type)
		return Type == Enum.InfoType.GamePass or Type == Enum.InfoType.Product
	end
	local Unsupported = "Only GamePass and Product are currently supported."
	-- RankProductsAsync: none, then more than 50, then a server's refusal, then each identifier (counted from 1)
	do
		local Stand = Before("RankProductsAsync")
		local Name = "MarketplaceService:RankProductsAsync()"
		Method(Marketplace, "RankProductsAsync", function(Self, List, ...)
			if #List == 0 then
				error(`{Name} must have at least one ProductIdentifier.`, 0)
			elseif #List > 50 then
				error(`{Name} must have fewer than 50 ProductIdentifiers in the input.`, 0)
			elseif IsServer() then
				error(`{Name} Cannot be called from the Server.`, 0)
			end
			for Index, Item in List do
				local Type = if type(Item) == "table" then Item.InfoType else nil
				if typeof(Type) ~= "EnumItem" or Type.EnumType ~= Enum.InfoType then
					error(`{Name}: Invalid ProductIdentifier at index {Index}`, 0)
				elseif Item.Id == nil then
					error(`{Name}: ProductIdentifier at index {Index} does not contain 'Id'`, 0)
				elseif not Supported(Type) then
					error(`{Name}: Found Unsupported InfoType at index {Index}. {Unsupported}`, 0)
				end
			end
			return Stand(Self, List, ...)
		end)
	end
	-- RecommendTopProductsAsync (a server refuses it first: lua/sides.rs): none, then each type (counted from 0)
	do
		local Stand = Before("RecommendTopProductsAsync")
		local Name = "MarketplaceService:RecommendTopProductsAsync()"
		Method(Marketplace, "RecommendTopProductsAsync", function(Self, Types, ...)
			if #Types == 0 then
				error(`{Name} must specify at least InfoType`, 0)
			end
			for Index, Type in Types do
				if typeof(Type) ~= "EnumItem" or Type.EnumType ~= Enum.InfoType then
					error(`{Name}: Invalid InfoType at index {Index - 1}`, 0)
				elseif not Supported(Type) then
					error(`{Name}: Found Unsupported InfoType at index {Index - 1}. {Unsupported}`, 0)
				end
			end
			return Stand(Self, Types, ...)
		end)
	end
end

-- AvatarCreationService's three ValidateUGC methods on a client. They share one call every 2 s, which a refused call doesn't use up.
-- An item is answered false and the reasons a little over 2 s later; a description with nothing in it raises at once. (Studio 0.752
-- and 0.751, tools/parity/probes/validate_ugc_client.luau and recording parity/validate_ugc_times/2026-12-23-115937-b49b02.) What a
-- head, a limb or an accessory with a handle is answered isn't recorded, so those stay the stand-in's.
if R.Side == "client" then
	local Service, Last = "AvatarCreationService", -math.huge
	local function Taken()
		if time() - Last < 2 then
			error("AvatarCreationService:validateUGCBodyPartAsync request limit of 1 events per 2 seconds reached. Please wait and try again.", 0)
		end
		Last = time()
	end
	local function Refused(...)
		task.wait(2.1)
		return false, { ... }
	end
	local BodyPart = R.Unemulated(Service, "ValidateUGCBodyPartAsync")
	Method(Service, "ValidateUGCBodyPartAsync", function(Self, Player, Item, Kind, ...)
		Taken()
		if Item:IsA("MeshPart") or Kind ~= Enum.BodyPart.Head then
			return BodyPart(Self, Player, Item, Kind, ...)
		end
		return Refused(
			`Uploaded asset should be a MeshPart but is a {Item.ClassName}.`,
			`Body part '{Item.Name}' does not follow R15 schema. The specific issues are: `,
			"Expected top-level instance to be a MeshPart named Head"
		)
	end)
	local Accessory = R.Unemulated(Service, "ValidateUGCAccessoryAsync")
	Method(Service, "ValidateUGCAccessoryAsync", function(Self, Player, Item, ...)
		Taken()
		if not Item:IsA("Accessory") then
			return Refused(`Uploaded asset should be a Accessory but is a {Item.ClassName}.`, "Detected the following error(s): Expected top-level instance to be a Accessory named *")
		elseif not Item:FindFirstChild("Handle") then
			return Refused("Could not find required Part called Handle inside of Accessory", "Detected the following error(s): ")
		end
		return Accessory(Self, Player, Item, ...)
	end)
	local FullBody = R.Unemulated(Service, "ValidateUGCFullBodyAsync")
	Method(Service, "ValidateUGCFullBodyAsync", function(Self, Player, Description, ...)
		Taken()
		if #Description:GetChildren() == 0 then
			error("AvatarCreationService::onPublishAuthorizationComplete invalid humanoid description - no children", 0)
		end
		return FullBody(Self, Player, Description, ...)
	end)
end

-- AssetService's creating and saving methods, what they refuse at once (0.751, our recording tool's client and server:
-- tools/parity/probes/world_service_answers.luau, world_create_asset.luau): a save in a place that is not published, or to a place id
-- that is none; a clone of a template id that is none (a client is refused first: lua/sides.rs); an asset made outside Studio.
do
	local Save = R.Unemulated("AssetService", "SavePlaceAsync")
	Method("AssetService", "SavePlaceAsync", function(Self, Parameters, ...)
		local PlaceId = if type(Parameters) == "table" and Parameters.PlaceId ~= nil then Parameters.PlaceId else game.PlaceId
		if type(PlaceId) == "number" and PlaceId <= 0 then
			error("Game:SavePlace placeID is not valid!", 0)
		end
		return Save(Self, Parameters, ...)
	end)
	local Clone = R.Unemulated("AssetService", "CreatePlaceAsync")
	Method("AssetService", "CreatePlaceAsync", function(Self, Name, TemplateId, ...)
		if TemplateId <= 0 then
			error("CreatePlaceAsync templatePlaceId <= 0, should be a positive value", 0)
		end
		return Clone(Self, Name, TemplateId, ...)
	end)
	for _, Name in { "CreateAssetAsync", "CreateAssetVersionAsync" } do
		local Create = R.Unemulated("AssetService", Name)
		Method("AssetService", Name, function(...)
			if not game:GetService("RunService"):IsStudio() then
				error("CreateAssetAsync and CreateAssetVersionAsync can only be used in Studio or Open Cloud Luau execution tasks", 0)
			end
			return Create(...)
		end)
	end
end

-- AssetService:GetGamePlacesAsync in an unpublished place, as a Studio play test's sides answer it (0.751: studio_web_answers):
-- after the web's wait, pages with no places, finished
Method("AssetService", "GetGamePlacesAsync", function()
	if not coroutine.isyieldable() then
		error("thread is not yieldable", 0)
	end
	task.wait(WebAnswerWait)
	return EmptyPages()
end)

-- A teleport a Studio play test's client asks for itself: refused there, as an error line and no error, with the events of a failed
-- teleport: OnTeleport (Failed, the place, "") and TeleportInitFailed (the player, Failure, the reason, the place, new options, which
-- name the server TeleportToPlaceInstance was given); its server hears TeleportInitFailed too, for place 0 and without options, and no
-- OnTeleport (0.751: studio_web_answers and parity/play_probe_122/2026-12-28-011200-8ad8f3). A running game's client is not measured:
-- the stand-in's.
do
	local Reason = "Only teleports sent by the server are supported during play testing"
	-- (over the link, on the server: loopback/remotes.rs service_arrived)
	R.TeleportArrived = function(Player)
		R.FireEvent(game:GetService("TeleportService"), "TeleportInitFailed", Player, Enum.TeleportResult.Failure, Reason, 0, nil)
	end
	for _, Name in { "Teleport", "TeleportToPlaceInstance", "TeleportToSpawnByName" } do
		local Stand = R.Unemulated("TeleportService", Name)
		Method("TeleportService", Name, function(Self, PlaceId, ...)
			local RunService = game:GetService("RunService")
			local Player = game:GetService("Players").LocalPlayer
			if RunService:IsServer() or not RunService:IsStudio() or not Player then
				return Stand(Self, PlaceId, ...)
			end
			R.LogLine("error", `raiseTeleportInitFailedEvent: Teleport failed because {Reason} (Failure)`, nil)
			R.LogLine("error", Reason, nil)
			R.FireEvent(Player, "OnTeleport", Enum.TeleportState.Failed, PlaceId, "")
			local Options = Instance.new("TeleportOptions")
			if Name == "TeleportToPlaceInstance" then
				Options.ServerInstanceId = (...)
			end
			R.FireEvent(Self, "TeleportInitFailed", Player, Enum.TeleportResult.Failure, Reason, PlaceId, Options)
			if R.SendChat then
				R.SendChat(Player)
			end
		end)
	end
end

-- Humanoid:ApplyAvatarRulesAsync given a table that names no rules category raises at once, as a Studio 0.751 play test's client does
-- (parity/observable_members/2026-12-19-104514-04c19f, RUI-KEYS: `ApplyAvatarRulesAsync({})`); any other call is answered as a member
-- nothing emulates. Here at the end, so no line above moves.
do
	local RulesBefore = R.Unemulated("Humanoid", "ApplyAvatarRulesAsync")
	Method("Humanoid", "ApplyAvatarRulesAsync", function(Self, Rules, ...)
		if type(Rules) == "table" and (type(Rules.AvatarRules) ~= "table" or next(Rules.AvatarRules) == nil) then
			error("Humanoid::ApplyAvatarRulesAsync(): avatarRules table expected a table with an 'AvatarRules' key naming at least one rules category", 0)
		end
		return RulesBefore(Self, Rules, ...)
	end)
end

-- A client's
-- AssetService:PromptImportAnimationClipFromVideoAsync raises that its feature is not enabled (Studio 0.751's engine, a client:
-- studio_content_services). A server's call is not recorded and is answered as before. Here at the end, so no line above moves.
do
	local ImportBefore = R.Unemulated("AssetService", "PromptImportAnimationClipFromVideoAsync")
	Method("AssetService", "PromptImportAnimationClipFromVideoAsync", function(...)
		if not game:GetService("RunService"):IsServer() then
			error("AssetService::PromptImportAnimationClipFromVideoAsync feature not enabled.", 0)
		end
		return ImportBefore(...)
	end)
end

-- TeleportService:PromptExperienceDetailsAsync on a client answers once its player closes the prompt or clicks Join, so it waits here,
-- where nothing shows the prompt (a Studio 0.751 play test's client had no result within 300 s, two takes: parity/play_probe_115 of
-- 2026-12-19). A client profile's `prompts` answer it (prompts.luau); a server's call is refused before (lua/sides.rs).
do
	local DetailsBefore = R.Unemulated("TeleportService", "PromptExperienceDetailsAsync")
	Method("TeleportService", "PromptExperienceDetailsAsync", function(...)
		if R.Side ~= "client" then
			return DetailsBefore(...)
		elseif not coroutine.isyieldable() then
			error("thread is not yieldable", 0)
		end
		Missing("TeleportService", "PromptExperienceDetailsAsync")
		return coroutine.yield()
	end)
end

-- Terrain has no resizeable faces (Studio 0.751, readonly_properties). Use the same Faces proxy as scripts for equality.
Getter("Terrain", "ResizeableFaces", function()
	return Faces.new()
end)

-- What Model:ScaleTo scales besides the parts, attachments, joints and effects above, each property by a power of the scale: a length or
-- a speed by the scale, a force, a torque or an impulse's limit by its cube, a spring's stiffness and a mover's P by its square,
-- a damping and a mover's D by its 2.5th power, JumpPower by its square root, PixelsPerStud by its inverse whatever the
-- SizingMode (every scriptable number, vector and CFrame property of every class Instance.new makes, at 2, 0.5 and 1 in Studio 0.751, a
-- client and a server: tools/parity/probes/studio_scale_to_members.luau). A CFrame scales its position. Not scaled: a Light's Range,
-- a ZOffset, a BillboardGui's ExtentsOffset and SizeOffset, an angular speed, a Responsiveness, Motor6D's and Bone's Transform.
-- Each class's properties stand in the order its Changed names them.
local ScalePowers = {
	AirController = { "TurnMaxTorque", 3, "BalanceMaxTorque", 3, "LinearImpulse", 1, "MoveMaxForce", 3 },
	AlignOrientation = { "MaxTorque", 3 },
	AlignPosition = { "MaxForce", 3, "MaxAxesForce", 3, "MaxVelocity", 1 },
	AngularVelocity = { "MaxTorque", 3 },
	AnimationConstraint = { "MaxForce", 3, "MaxTorque", 3, "Transform", 1 },
	BallSocketConstraint = { "Radius", 1, "MaxFrictionTorque", 3 },
	BillboardGui = { "DistanceLowerLimit", 1, "DistanceStep", 1, "DistanceUpperLimit", 1, "MaxDistance", 1 },
	BodyAngularVelocity = { "MaxTorque", 3, "P", 2 },
	BodyForce = { "Force", 3 },
	BodyGyro = { "MaxTorque", 3, "P", 2, "D", 2.5 },
	BodyPosition = { "MaxForce", 3, "P", 2, "D", 2.5 },
	BodyThrust = { "Location", 1, "Force", 3 },
	BodyVelocity = { "Velocity", 1, "MaxForce", 3, "P", 2 },
	ClickDetector = { "MaxActivationDistance", 1 },
	ClimbController = { "BalanceMaxTorque", 3, "MoveMaxForce", 3 },
	ControllerManager = { "BaseMoveSpeed", 1 },
	ControllerPartSensor = { "SearchDistance", 1 },
	CylindricalConstraint = { "Size", 1, "LowerLimit", 1, "UpperLimit", 1, "MotorMaxForce", 3, "Velocity", 1, "ServoMaxForce", 3, "Speed", 1, "TargetPosition", 1, "MotorMaxTorque", 3, "ServoMaxTorque", 3 },
	Dialog = { "TriggerOffset", 1 },
	DigitsRigDescription = {},
	DragDetector = { "MaxActivationDistance", 1, "MinDragTranslation", 1, "MaxDragTranslation", 1, "DragFrame", 1 },
	Explosion = { "BlastPressure", 2, "BlastRadius", 1 },
	Fire = { "Heat", 1, "Size", 1 },
	GroundController = { "BalanceMaxTorque", 3, "GroundOffset", 1, "StandForce", 3, "StandSpeed", 1 },
	HingeConstraint = { "Radius", 1, "MotorMaxTorque", 3, "ServoMaxTorque", 3 },
	Humanoid = { "HipHeight", 1, "WalkSpeed", 1, "JumpPower", 0.5, "JumpHeight", 1, "NameDisplayDistance", 1, "HealthDisplayDistance", 1, "CameraOffset", 1 },
	HumanoidRigDescription = {},
	IKControl = { "EndEffectorOffset", 1, "Offset", 1 },
	LineForce = { "Magnitude", 1, "MaxForce", 3 },
	LinearVelocity = { "MaxForce", 3, "MaxPlanarAxesForce", 3, "MaxAxesForce", 3, "LineVelocity", 1, "PlaneVelocity", 1, "VectorVelocity", 1 },
	PrismaticConstraint = { "Size", 1, "LowerLimit", 1, "UpperLimit", 1, "MotorMaxForce", 3, "Velocity", 1, "ServoMaxForce", 3, "Speed", 1, "TargetPosition", 1 },
	ProceduralModel = { "Size", 1 },
	ProximityPrompt = { "MaxActivationDistance", 1 },
	RocketPropulsion = { "MaxSpeed", 1, "MaxThrust", 3, "ThrustP", 2, "ThrustD", 2.5, "TurnP", 2, "TurnD", 2.5, "MaxTorque", 3 },
	RodConstraint = { "Length", 1, "Thickness", 1 },
	RopeConstraint = { "Thickness", 1, "Length", 1, "WinchForce", 3, "WinchSpeed", 1, "WinchTarget", 1 },
	Smoke = { "RiseVelocity", 1, "Size", 1 },
	Sound = { "RollOffMinDistance", 1, "RollOffMaxDistance", 1 },
	SpringConstraint = { "Radius", 1, "Thickness", 1, "MaxLength", 1, "MinLength", 1, "Damping", 2.5, "FreeLength", 1, "MaxForce", 3, "Stiffness", 2 },
	SurfaceGui = { "PixelsPerStud", -1 },
	SwimController = { "PitchMaxTorque", 3, "RollMaxTorque", 3 },
	Tool = { "Grip", 1 },
	Torque = { "Torque", 3 },
	TorsionSpringConstraint = { "Radius", 1, "Damping", 2.5, "MaxTorque", 3, "Stiffness", 2 },
	UniversalConstraint = { "Radius", 1 },
	VectorForce = { "Force", 3 },
	VehicleSeat = { "MaxSpeed", 1, "Torque", 3 },
}
ScalePowers.Flag = ScalePowers.Tool
for _, Name in { "Accessory", "Accoutrement", "Hat" } do
	ScalePowers[Name] = { "AttachmentPoint", 1 }
end
local function TposeAdjustments(Class, ...)
	for _, Name in { ... } do
		table.insert(ScalePowers[Class], Name .. "TposeAdjustment")
		table.insert(ScalePowers[Class], 1)
	end
end
for _, Name in { "Thumb", "Index", "Middle", "Ring", "Pinky" } do
	for Digit = 1, 3 do
		-- (formatted: a script that makes a "1" would share one kept here, and its heap snapshot would miss it)
		TposeAdjustments("DigitsRigDescription", string.format("%s%d", Name, Digit))
	end
end
for _, Name in { "Thumb", "Index", "Middle", "Ring", "Pinky" } do
	table.insert(ScalePowers.DigitsRigDescription, Name .. "Range")
	table.insert(ScalePowers.DigitsRigDescription, 1)
end
TposeAdjustments("HumanoidRigDescription", "Root", "Waist", "Spine", "Chest", "Neck", "HeadBase")
for _, Side in { "Left", "Right" } do
	TposeAdjustments("HumanoidRigDescription", Side .. "Clavicle", Side .. "Shoulder", Side .. "Elbow", Side .. "Wrist")
end
for _, Side in { "Left", "Right" } do
	TposeAdjustments("HumanoidRigDescription", Side .. "Hip", Side .. "Knee", Side .. "Ankle", Side .. "ToeBase")
end
-- An R15's scale values go by the scale too, with their Changed, but not its BodyTypeScale and BodyProportionScale. They resize no body
-- here as a script's write does: ScaleTo has sized the parts, and their OriginalSizes stay (studio_scale_to_hip_height "rig",
-- loopback/scale_to_values).
local BodyScale = { "Value", 1 }
local BodyScales = { BodyWidthScale = BodyScale, BodyHeightScale = BodyScale, BodyDepthScale = BodyScale, HeadScale = BodyScale }
-- (past the range a script's write is held in: a Fire of Size 20 reads 40 at 2. The others are held in theirs, as a write is)
local ScaledPastLimits = { Fire = true, Smoke = true }
-- (a square or a cube multiplied in one factor at a time, where the other classes take the scale's own first: a last bit)
local OneByOne = { AngularVelocity = true, CylindricalConstraint = true, HingeConstraint = true, PrismaticConstraint = true, SpringConstraint = true }
-- Value times a power of By (both floats, as each product)
local function Powered(Value, Power, By, Single)
	if Power == 1 then
		return Value * By
	elseif Power == -1 then
		return Value / By
	elseif Power % 1 ~= 0 then
		return Value * vector.create(By ^ Power, 0, 0).x
	elseif Single then
		Value = Value * By * By
		return if Power == 3 then Value * By else Value
	end
	local Square = vector.create(By * By, 0, 0).x
	return Value * (if Power == 3 then vector.create(Square * By, 0, 0).x else Square)
end
-- The model keeps each value at scale 1 (Powered by the old scale's inverse) and scales that one on, as it does a part's size, while the
-- property reads what the model last gave it and the instance stays in the model: so a spring's FreeLength, held at 0.1, a MaxForce too
-- small for a float and any value at 1.7 are what they were again at 1. Another value, a clone, a nested model's own ScaleTo
-- and leaving the model, also to come back, start again from the value it reads (Studio 0.751, client and server: studio_scale_to_members
-- "exact" and "back", studio_scale_to_kept "kept"). R.AtScaleOne and R.KeepAtScaleOne hold them, by instance and the property's place in ScalePowers.
R.ScaleMembers = function(Model, Self, Old, Scale)
	if Old == Scale then
		return
	end
	local Class = Self.ClassName
	local Powers = ScalePowers[Class] or Class == "NumberValue" and Self.Parent and Self.Parent:IsA("Humanoid") and BodyScales[Self.Name]
	if not Powers then
		return
	end
	local Inverse, Single = vector.create(1 / Old, 0, 0).x, OneByOne[Class]
	for Index = 1, #Powers, 2 do
		local Name, Power = Powers[Index], Powers[Index + 1]
		local Value = RawGet(Self, Name)
		if Value == nil then
			Value = Self[Name]
		end
		local Kind = typeof(Value)
		-- (a number in a vector: its products are floats)
		local X, Y, Z = R.AtScaleOne(Model, Self, Index, Value)
		local First = if X then (if Kind == "Vector2" then Vector2.new(X, Y) else vector.create(X, Y, Z)) else Powered(if Kind == "number" then vector.create(Value, 0, 0) elseif Kind == "CFrame" then Value.Position else Value, Power, Inverse, Single)
		local New = Powered(First, Power, Scale, Single)
		if Kind == "number" then
			New = New.x
		elseif Kind == "CFrame" then
			New = Value.Rotation + New
		end
		if Powers == BodyScale then
			R.WriteBodyScale(Self, New)
		elseif Name == "CameraOffset" then
			RawSet(Self, Name, New, "unsignalled") -- (Studio fires no Changed for it)
		elseif ScaledPastLimits[Class] then
			RawSet(Self, Name, New)
		else
			Self[Name] = New
		end
		R.KeepAtScaleOne(Model, Self, Index, RawGet(Self, Name), First.X, First.Y, if Kind == "Vector2" then 0 else First.Z)
	end
end

-- A submitted file can outlive a cancelled or non-yieldable caller. Its callback can
-- yield without holding up the caller (api_direct_request_lifetime).
R.AwaitPreload = function(Pending, Callback, Detached, Number, Direct)
	local Maker = coroutine.running()
	local Caller = if coroutine.isyieldable() then Maker else nil
	local function Complete()
		local Wait, Entries, Never
		repeat
			task.wait()
			Wait, Entries, Never = R.PollPreload(Pending)
		until Wait ~= nil
		if Wait > 0 then task.wait(Wait) elseif not Detached and Direct then task.wait() end
		for _, Entry in Entries do
			R.FinishPreload(Entry[1], Entry[2], Number)
			if Callback then
				local Final = EnumItem("AssetFetchStatus", if Entry[2] then "Success" else "Failure")
				if Detached then
					R.RunAssetHandler(Callback, Maker, Entry[1], Final)
				else
					Callback(Entry[1], Final)
				end
			end
		end
		if not Detached then
			if Never then coroutine.yield() end
		elseif Caller and not Never then
			R.ResumeAssetWaiter(Caller)
		end
	end
	if not Detached then return Complete() end
	R.StartAssetRequest(Complete)
	if not Caller then error("thread is not yieldable", 0) end
	coroutine.yield()
	Caller = nil
end

-- Local image requests publish success before the Heartbeat observer. The callback
-- follows the observer, then the original caller resumes after the next render.
R.WaitImage = function(Assets, Callback, Beats)
	for _ = 1, Beats do task.wait() end
	for _, List in Assets do
		for _, Entry in List do R.FinishPreload(Entry[1], true) end
	end
	if Callback then
		task.defer(task.defer, coroutine.running())
		coroutine.yield()
		for _, List in Assets do
			for _, Entry in List do task.spawn(Callback, Entry[1], EnumItem("AssetFetchStatus", "Success")) end
		end
	end
	R.WaitPreload()
end

-- One response per registered clip. Its notifications survive cancellation of a caller.
-- Detach the batch before notifying anyone so a callback can request another clip.
do
	local Pending
	local function Deliver(Batch)
		R.WaitPreload(nil, 0)
		if Pending == Batch then Pending = nil end
		for _, Group in Batch.Order do
			for Index, Callback in Group.Callbacks do
				if Index == #Group.Callbacks then R.ReportRegistered(Group.Id, false) end
				if Callback then task.spawn(Callback, Group.Id, EnumItem("AssetFetchStatus", "Success")) end
			end
		end
	end

	local function ReportReady(Ready, Callback)
		for Index = 1, #Ready do
			local Entry = Ready[Index]
			if type(Entry) == "string" then
				R.ReportLoading(Entry)
			else
				R.ReportRegistered(Entry[1], true)
				if Callback then task.spawn(Callback, Entry[1], EnumItem("AssetFetchStatus", "Success")) end
			end
		end
	end

	R.WaitRegistered = function(Items, Assets, Callback, Ready, Frame)
		local Batch = Pending
		if not Batch or Batch.Frame ~= Frame then
			Batch = { Frame = Frame, Order = {}, ById = {}, Count = 0 }
		end
		-- An early callback can defer the caller. Break ties in the original submission order.
		Batch.Count += 1
		local Submitted = Batch.Count
		local Last = 1 -- a request that was already ready
		for Index = 1, rawlen(Items) do
			local Held = Assets[Index]
			if not Held then continue end
			for _, Entry in Held do
				local Id = Entry[1]
				if not Callback and R.FetchStatus(Id) == "Success" then
					Ready = Ready or {}
					table.insert(Ready, Entry)
					continue
				end
				local Group = Batch.ById[Id]
				if not Group then
					R.GroupRegistered(Id)
					Group = { Id = Id, Rank = #Batch.Order + 2, Callbacks = {} }
					table.insert(Batch.Order, Group)
					Batch.ById[Id] = Group
				end
				table.insert(Group.Callbacks, Callback or false)
				Last = math.max(Last, Group.Rank)
			end
		end
		if Pending ~= Batch and #Batch.Order > 0 then
			Pending = Batch
			task.spawn(Deliver, Batch)
		end
		if Ready then
			-- A mixed list must still notify the new clip if the original caller is cancelled.
			local Detached = Callback and Last > 1
			if Detached then task.defer(ReportReady, Ready, Callback) end
			task.defer(coroutine.running())
			coroutine.yield()
			if not Detached then ReportReady(Ready, Callback) end
		end
		R.WaitPreload(nil, Last, Submitted)
	end
end
return true
