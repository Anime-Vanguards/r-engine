-- TextService:GetTextBoundsAsync(GetTextBoundsParams), part 1 of 4 (text_bounds_faces, text_bounds_cloud and text_bounds_text are
-- the others, each short enough for one capture): whether a call waits for its face to load (the first call of a face the
-- client has not loaded yields; a call that cannot yield, from a metamethod, raises; a face that resolves to a loaded one does
-- not), and GetTextBoundsParams' defaults and how Size and Width store. A server has no typesetting (--server). When a face
-- finishes loading depends on the machine, so no line prints the order of a yielding call against other threads.
local TextService = game:GetService("TextService")
local Families = "rbxasset://fonts/families/"

local function Params(Text, Face, Size, Width, Rich)
	local Made = Instance.new("GetTextBoundsParams")
	Made.Text = Text
	if Face then
		Made.Font = Face
	end
	if Size then
		Made.Size = Size
	end
	if Width then
		Made.Width = Width
	end
	if Rich ~= nil then
		Made.RichText = Rich
	end
	return Made
end

local function Show(Value)
	if typeof(Value) == "Vector2" then
		return `{P.f32(Value.X)} {P.f32(Value.Y)}`
	end
	return `{typeof(Value)} {tostring(Value)}`
end

local function Bounds(Made)
	local Ok, Result = pcall(function()
		return TextService:GetTextBoundsAsync(Made)
	end)
	return if Ok then Show(Result) else "error " .. P.err(Result)
end

-- a call from a metamethod, which cannot yield
local function FromMetamethod(Made)
	local Meta = setmetatable({}, {
		__index = function()
			return Show(TextService:GetTextBoundsAsync(Made))
		end,
	})
	local Ok, Result = pcall(function()
		return Meta.Bounds
	end)
	return if Ok then "ok " .. Result else "error " .. P.err(Result)
end

local function FaceText(Face)
	return `{string.gsub(Face.Family, "^" .. Families, "")} {Face.Weight.Name} {Face.Style.Name}`
end
-- Loading: the first call of a face waits for it, a second call does not, a face that resolves to a loaded one does not
do
	local Face = Font.fromEnum(Enum.Font.Bangers)
	local First = "pending"
	local Thread = coroutine.create(function()
		First = Bounds(Params("Hello", Face, 20))
	end)
	coroutine.resume(Thread)
	print("first call of a face:", coroutine.status(Thread), First)
	for _ = 1, 600 do
		if First ~= "pending" then
			break
		end
		task.wait()
	end
	print("first call returned:", First)
	local Second = "pending"
	local Again = coroutine.create(function()
		Second = Bounds(Params("Hello", Face, 20))
	end)
	coroutine.resume(Again)
	print("the same face again:", coroutine.status(Again), Second)
	print("the same face from a metamethod:", FromMetamethod(Params("Hello", Face, 20)))
end
print("a face not loaded, from a metamethod:", FromMetamethod(Params("Hello", Font.fromEnum(Enum.Font.Creepster), 20)))
for _ = 1, 30 do
	task.wait()
end
print("the same face 30 frames later:", FromMetamethod(Params("Hello", Font.fromEnum(Enum.Font.Creepster), 20)))
print("SourceSansPro Medium from a metamethod:", FromMetamethod(Params("Hello", Font.new(Families .. "SourceSansPro.json", Enum.FontWeight.Medium), 20)))
print("SourceSansPro Thin from a metamethod:", FromMetamethod(Params("Hello", Font.new(Families .. "SourceSansPro.json", Enum.FontWeight.Thin), 20)))
print("SourceSansPro Heavy from a metamethod:", FromMetamethod(Params("Hello", Font.new(Families .. "SourceSansPro.json", Enum.FontWeight.Heavy), 20)))
do
	local Ready, Waits = {}, {}
	for _, Item in Enum.Font:GetEnumItems() do
		local Ok, Face = pcall(Font.fromEnum, Item)
		if Ok and Item.Name ~= "Unknown" then
			local Outcome = FromMetamethod(Params("Hi", Face, 14))
			table.insert(if string.sub(Outcome, 1, 3) == "ok " then Ready else Waits, Item.Name)
		end
	end
	table.sort(Ready)
	print("Enum.Font faces ready:", table.concat(Ready, " "))
end
print("FredokaOne:", Bounds(Params("Hello", Font.fromEnum(Enum.Font.FredokaOne), 20)))
print("FredokaOne Bold from a metamethod:", FromMetamethod(Params("Hello", Font.new(Families .. "FredokaOne.json", Enum.FontWeight.Bold), 20)))
print("FredokaOne Italic from a metamethod:", FromMetamethod(Params("Hello", Font.new(Families .. "FredokaOne.json", Enum.FontWeight.Regular, Enum.FontStyle.Italic), 20)))

-- GetTextBoundsParams: defaults, and what Size and Width store
do
	local Made = Instance.new("GetTextBoundsParams")
	print("defaults:", `"{Made.Text}"`, FaceText(Made.Font), P.num(Made.Size), P.num(Made.Width), Made.RichText)
	print("default bounds:", Bounds(Made))
	local Sized = Params("Hello", Font.fromEnum(Enum.Font.FredokaOne))
	for _, Size in { 14.5, 14.99, 15.5, 0.5, 0.2, 0, -3, 99.9, 100.4, 500, 0 / 0, 2 ^ 31, math.huge, -math.huge, "12", "x" } do
		local Ok, Message = pcall(function()
			Sized.Size = Size
		end)
		print("Size =", P.num(Size), "reads", if Ok then P.num(Sized.Size) else "error " .. P.err(Message), "measures", Bounds(Sized))
	end
	for _, Width in { -3, 0.5, 99.5, math.huge, 0 / 0 } do
		Made.Width = Width
		print("Width =", P.num(Width), "reads", P.num(Made.Width))
	end
	print("returns:", P.try(function()
		return select("#", TextService:GetTextBoundsAsync(Params("Hi")))
	end))
end
