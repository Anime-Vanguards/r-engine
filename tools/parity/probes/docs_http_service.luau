-- HttpService's local methods as Roblox's reference states them (expected/docs_http_service.txt names the page): UrlEncode's
-- example, GenerateGUID's shape (8-4-4-4-12 hex digits, version 4, variant 1, curly braces by default), JSONEncode's
-- empty table as "[]", an array winning over string keys, a cycle's error, inf, nan and buffers accepted, JSONDecode's
-- empty object, objects and arrays as tables, and invalid input's error. Nothing here sends a request.
-- members: HttpService:UrlEncode, HttpService:GenerateGUID, HttpService:JSONEncode, HttpService:JSONDecode
local HttpService = game:GetService("HttpService")

-- "when you encode the URL https://www.roblox.com/discover#/, this method returns ..."
print("url-encode " .. HttpService:UrlEncode("https://www.roblox.com/discover#/"))

-- GUIDs: "32 hexadecimal digits, displayed in five groups separated by hyphens in the form 8-4-4-4-12 for a total of 36
-- characters"; version 4 (the third group starts with 4), variant 1 (the fourth group starts with 8, 9, a or b)
local function Shape(Guid)
	local Core = Guid
	local Braced = string.sub(Guid, 1, 1) == "{" and string.sub(Guid, -1) == "}"
	if Braced then
		Core = string.sub(Guid, 2, -2)
	end
	local Groups = string.split(Core, "-")
	local Lengths = {}
	local AllHex = true
	for _, Group in Groups do
		table.insert(Lengths, tostring(#Group))
		if string.find(Group, "[^%x]") then
			AllHex = false
		end
	end
	local Version = string.sub(Groups[3] or "", 1, 1)
	local Variant = string.lower(string.sub(Groups[4] or "", 1, 1))
	return string.format("len %d braced %s groups %s hex %s version %s variant %s", #Guid, tostring(Braced), table.concat(Lengths, "-"),
		tostring(AllHex), Version, tostring(Variant == "8" or Variant == "9" or Variant == "a" or Variant == "b"))
end
-- wrapInCurlyBraces defaults to true
print("guid-default " .. Shape(HttpService:GenerateGUID()))
print("guid-braces " .. Shape(HttpService:GenerateGUID(true)))
print("guid-plain " .. Shape(HttpService:GenerateGUID(false)))
-- random: two in a row differ
print("guid-distinct " .. tostring(HttpService:GenerateGUID(false) ~= HttpService:GenerateGUID(false)))

-- "An empty Luau table ({}) generates an empty JSON array (e.g. [])"
print("encode-empty " .. HttpService:JSONEncode({}))
print("encode-type " .. type(HttpService:JSONEncode({ a = 1 })))
-- "If a table contains both, an array takes priority (string keys are ignored)"
local Mixed = HttpService:JSONDecode(HttpService:JSONEncode({ 10, 20, Name = "x" }))
print("encode-mixed " .. #Mixed .. " " .. P.nums(Mixed[1], Mixed[2]) .. " " .. tostring(Mixed.Name))
-- "Cyclic table references cause an error"
local Cycle = {}
Cycle.Self = Cycle
print("encode-cycle-ok " .. tostring((pcall(HttpService.JSONEncode, HttpService, Cycle))))
-- "This method allows values such as inf and nan"
print("encode-inf-ok " .. tostring((pcall(HttpService.JSONEncode, HttpService, { math.huge }))))
print("encode-nan-ok " .. tostring((pcall(HttpService.JSONEncode, HttpService, { 0 / 0 }))))
-- "This method also accepts buffers up to 50 MiB"
local BufferOk, BufferJson = pcall(HttpService.JSONEncode, HttpService, buffer.fromstring("docs"))
print("encode-buffer " .. tostring(BufferOk) .. " " .. type(BufferJson))
-- encode then decode keeps a dictionary and an array
local Round = HttpService:JSONDecode(HttpService:JSONEncode({ Word = "hi", List = { 1, 2, 3 }, Flag = true }))
print("round-trip " .. Round.Word .. " " .. #Round.List .. " " .. P.num(Round.List[3]) .. " " .. tostring(Round.Flag))

-- "An empty JSON object generates an empty Luau table ({})"
local Empty = HttpService:JSONDecode("{}")
print("decode-empty " .. type(Empty) .. " " .. tostring(next(Empty)))
local Object = HttpService:JSONDecode('{"a":1,"b":"two","c":[true,false],"d":{"e":2.5}}')
print("decode-object " .. P.num(Object.a) .. " " .. Object.b .. " " .. tostring(Object.c[1]) .. " " .. tostring(Object.c[2]) .. " " .. P.num(Object.d.e))
local Array = HttpService:JSONDecode("[3,1,2]")
print("decode-array " .. #Array .. " " .. P.nums(Array[1], Array[2], Array[3]))
-- "If the input string is not a valid JSON object, this method will throw an error"
print("decode-invalid-ok " .. tostring((pcall(HttpService.JSONDecode, HttpService, "{"))))
print("decode-garbage-ok " .. tostring((pcall(HttpService.JSONDecode, HttpService, "not json"))))
print("decode-unclosed-ok " .. tostring((pcall(HttpService.JSONDecode, HttpService, '{"a":1'))))
