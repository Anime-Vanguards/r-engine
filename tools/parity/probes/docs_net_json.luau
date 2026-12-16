-- HttpService's JSON, URL and GUID helpers as the HttpService reference states them, on a client and a server alike (each
-- "can be used regardless of whether HTTP requests are enabled"): JSONEncode's empty table, mixed keys, dictionaries,
-- cycles, inf and nan, buffers; JSONDecode's empty object, key types and invalid input; UrlEncode's own example; and
-- GenerateGUID's documented form (lengths, braces by default, the 8-4-4-4-12 groups). No encoding is
-- printed beyond what the page decides (its first character, or the page's own example).
local HttpService = game:GetService("HttpService")
local function Status(Ok)
	return if Ok then "ok" else "error"
end
local function Pairs(Value)
	local Keys = {}
	for K, V in Value do
		table.insert(Keys, tostring(K) .. "=" .. tostring(V))
	end
	table.sort(Keys)
	return table.concat(Keys, " ")
end
local function KeyTypes(Value)
	local Kinds = {}
	for K in Value do
		Kinds[typeof(K)] = true
	end
	local List = {}
	for Kind in Kinds do
		table.insert(List, Kind)
	end
	table.sort(List)
	return table.concat(List, " ")
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#JSONEncode: "An empty Luau table (`{}`) generates an empty JSON array (e.g. `[]`)."
print("JSONEncode({}): " .. HttpService:JSONEncode({}))
local Mixed = HttpService:JSONEncode({ 10, 20, Name = "x" })
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#JSONEncode: "If a table contains both, an array takes priority (string keys are ignored)."
print("mixed keys, encoded as: " .. string.sub(Mixed, 1, 1) .. ", decoded back: " .. Pairs(HttpService:JSONDecode(Mixed)))
local Dictionary = HttpService:JSONEncode({ Name = "x", Flag = true })
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#JSONEncode: "This method transforms a Luau table into a JSON object or array"
print("dictionary, encoded as: " .. string.sub(Dictionary, 1, 1) .. ", decoded back: " .. Pairs(HttpService:JSONDecode(Dictionary)))
local Cycle = {}
Cycle.Self = Cycle
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#JSONEncode: "Cyclic table references cause an error."
print("cyclic table: " .. Status(pcall(HttpService.JSONEncode, HttpService, Cycle)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#JSONEncode: "This method allows values such as `inf` and `nan` which are not valid JSON."
print("inf: " .. Status(pcall(HttpService.JSONEncode, HttpService, { math.huge })))
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#JSONEncode: "This method allows values such as `inf` and `nan` which are not valid JSON."
print("nan: " .. Status(pcall(HttpService.JSONEncode, HttpService, { 0 / 0 })))
local Ok, Buffer = pcall(HttpService.JSONEncode, HttpService, buffer.create(16))
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#JSONEncode: "This method also accepts `Library.buffer|buffers` up to 50 MiB, which it encodes to base64 (and often compresses) before converting to a JSON object."
print("buffer: " .. Status(Ok) .. ", encoded as: " .. (if Ok then string.sub(Buffer, 1, 1) else "-"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#JSONDecode: "An empty JSON object generates an empty Luau table (`{}`)."
print("JSONDecode('{}'): " .. typeof(HttpService:JSONDecode("{}")) .. ", empty " .. tostring(next(HttpService:JSONDecode("{}")) == nil))
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#JSONDecode: "Keys of the table are strings or numbers but not both."
print("JSONDecode('[1,2,3]') keys: " .. KeyTypes(HttpService:JSONDecode("[1,2,3]")) .. ", " .. Pairs(HttpService:JSONDecode("[1,2,3]")))
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#JSONDecode: "Keys of the table are strings or numbers but not both."
print("JSONDecode('{\"a\":1}') keys: " .. KeyTypes(HttpService:JSONDecode('{"a":1}')))
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#JSONDecode: "If the `input` string is not a valid JSON object, this method will throw an error."
print("JSONDecode of invalid JSON: " .. Status(pcall(HttpService.JSONDecode, HttpService, "{not json")))
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#UrlEncode: "when you encode the URL `https://www.roblox.com/discover#/`, this method returns `https%3A%2F%2Fwww%2Eroblox%2Ecom%2Fdiscover%23%2F`"
print("UrlEncode: " .. HttpService:UrlEncode("https://www.roblox.com/discover#/"))
local Braced = HttpService:GenerateGUID()
local Plain = HttpService:GenerateGUID(false)
local Pattern = "^%x%x%x%x%x%x%x%x%-%x%x%x%x%-%x%x%x%x%-%x%x%x%x%-%x%x%x%x%x%x%x%x%x%x%x%x$"
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#GenerateGUID: "`true`: `{94b717b2-d54f-4340-a504-bd809ef5bf5c}`" (wrapInCurlyBraces' default: true)
print("GenerateGUID(): " .. #Braced .. " characters, braces " .. tostring(string.sub(Braced, 1, 1) == "{" and string.sub(Braced, -1) == "}")
	.. ", 8-4-4-4-12 " .. tostring(string.match(string.sub(Braced, 2, -2), Pattern) ~= nil))
-- docs: https://create.roblox.com/docs/reference/engine/classes/HttpService#GenerateGUID: "displayed in five groups separated by hyphens in the form `8-4-4-4-12` for a total of 36 characters"
print("GenerateGUID(false): " .. #Plain .. " characters, 8-4-4-4-12 " .. tostring(string.match(Plain, Pattern) ~= nil))
