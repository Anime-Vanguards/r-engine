-- TextService:GetTextBoundsAsync, part 3 of 4 (text_bounds.luau): cloud families (rbxassetid://), which a client downloads face
-- by face.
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
local Pangram = "The quick brown fox jumps over the lazy dog"
local Ascii = {}
for Code = 33, 126 do
	table.insert(Ascii, string.char(Code))
end
local Samples = { Pangram, table.concat(Ascii) }
local function Signature(Face)
	local Parts = {}
	for _, Text in Samples do
		for _, Size in { 14, 20, 48 } do
			table.insert(Parts, Bounds(Params(Text, Face, Size)))
		end
	end
	return table.concat(Parts, " | ")
end

-- Cloud families (Roblox's font catalogue, rbxassetid://<id>: Poppins, Prompt, PT Serif, Rubik, Builder Mono): a client downloads
-- each face on its first call; a weight or style a family lacks measures as and loads the face it picks (Bold from SemiBold up,
-- else Regular, in the style asked, else the other); an id that is no asset raises after its load; texts of the same id load once
local Poppins = "rbxassetid://11702779409"
do
	local First = "pending"
	local Thread = coroutine.create(function()
		First = Bounds(Params("Hello", Font.new(Poppins, Enum.FontWeight.Bold), 20))
	end)
	coroutine.resume(Thread)
	print("first call of a cloud face:", coroutine.status(Thread), First)
	for _ = 1, 600 do
		if First ~= "pending" then
			break
		end
		task.wait()
	end
	print("first call returned:", First)
end
print("the same face from a metamethod:", FromMetamethod(Params("Hello", Font.new(Poppins, Enum.FontWeight.Bold), 20)))
print("its italic, not loaded, from a metamethod:", FromMetamethod(Params("Hello", Font.new(Poppins, Enum.FontWeight.Bold, Enum.FontStyle.Italic), 20)))
for _, Text in { Poppins .. " ", "rbxassetid:// 11702779409", "https://www.roblox.com/asset/?id=11702779409", "HTTPS://www.roblox.com/asset?id=11702779409", "rbxassetid://011702779409", "rbxassetid://11702779409&version=1" } do
	print("family", `"{Text}"`, "Bold from a metamethod:", FromMetamethod(Params("Hello", Font.new(Text, Enum.FontWeight.Bold), 20)))
end
local function Wait(Made)
	local Result = "pending"
	task.spawn(function()
		Result = Bounds(Made)
	end)
	for _ = 1, 600 do
		if Result ~= "pending" then
			break
		end
		task.wait()
	end
	return Result
end
local PTSerif = "rbxassetid://12187606624"
print("PT Serif Regular:", Wait(Params("Hello", Font.new(PTSerif, Enum.FontWeight.Regular), 20)))
for _, Weight in { "Thin", "Medium" } do
	print("PT Serif", Weight, "from a metamethod:", FromMetamethod(Params("Hello", Font.new(PTSerif, Enum.FontWeight[Weight]), 20)))
end
print("PT Serif SemiBold from a metamethod:", FromMetamethod(Params("Hello", Font.new(PTSerif, Enum.FontWeight.SemiBold), 20)))
print("PT Serif Bold:", Wait(Params("Hello", Font.new(PTSerif, Enum.FontWeight.Bold), 20)))
print("PT Serif ExtraBold from a metamethod:", FromMetamethod(Params("Hello", Font.new(PTSerif, Enum.FontWeight.ExtraBold), 20)))
print("PT Serif SemiBold Italic from a metamethod:", FromMetamethod(Params("Hello", Font.new(PTSerif, Enum.FontWeight.SemiBold, Enum.FontStyle.Italic), 20)))
for _, Entry in {
	{ "11702779409", "Bold", "Normal" },
	{ "11702779409", "Bold", "Italic" },
	{ "11702779409", "ExtraBold", "Normal" },
	{ "11702779409", "Medium", "Normal" },
	{ "12187607287", "ExtraBold", "Normal" },
	{ "12187606624", "Bold", "Normal" },
	{ "12187365977", "ExtraBold", "Normal" },
	{ "16658246179", "Regular", "Normal" },
} do
	local Face = Font.new("rbxassetid://" .. Entry[1], Enum.FontWeight[Entry[2]], Enum.FontStyle[Entry[3]])
	for _, Text in { "Hello world, Level 12", "Join Match", "x2 +5%" } do
		print("cloud", Entry[1], Entry[2], Entry[3], `"{Text}"`, Wait(Params(Text, Face, 20)))
	end
	print("cloud", Entry[1], Entry[2], Entry[3], "wraps", Bounds(Params("Hello world, Level 12", Face, 14, 60)))
end
for _, Pair in {
	{ "12187606624 ExtraLight Normal", "12187606624 Regular Normal" },
	{ "12187606624 SemiBold Italic", "12187606624 Bold Italic" },
	{ "12187365977 Thin Normal", "12187365977 Regular Normal" },
	{ "12187365977 Thin Normal", "12187365977 Light Normal" },
	{ "16658246179 Heavy Italic", "16658246179 Bold Normal" },
	{ "11702779409 SemiBold Normal", "11702779409 Bold Normal" },
} do
	local Faces = {}
	for Index, Name in Pair do
		local Id, Weight, Style = string.match(Name, "^(%S+) (%S+) (%S+)$")
		Faces[Index] = Font.new("rbxassetid://" .. Id, Enum.FontWeight[Weight], Enum.FontStyle[Style])
		Wait(Params("Hi", Faces[Index], 20))
	end
	print("cloud face", Pair[1], "measures as", Pair[2], Signature(Faces[1]) == Signature(Faces[2]))
end
for _, Text in { "rbxassetid://abc", "rbxassetid://0", "rbxassetid://", "rbxassetid://-5", "rbxassetid://99999999999999999999999" } do
	print("family", `"{Text}"`, "from a metamethod:", FromMetamethod(Params("Hi", Font.new(Text), 20)), "| a call:", Wait(Params("Hi", Font.new(Text), 20)), "| another weight from a metamethod:", FromMetamethod(Params("Hi", Font.new(Text, Enum.FontWeight.Bold), 20)))
end
for _, Text in { "RBXASSETID://11702779409", " rbxassetid://11702779409", "foo://11702779409", "11702779409" } do
	print("family", `"{Text}"`, Wait(Params("Hi", Font.new(Text), 20)))
end
