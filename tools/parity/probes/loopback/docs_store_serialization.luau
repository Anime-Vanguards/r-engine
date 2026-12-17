-- parity: loopback
-- What a data store keeps of a value, as the data store guides state it: booleans, numbers, strings, tables and buffers come
-- back, a table whose length is 0 has its numeric keys turned into strings, a string that is not UTF-8 is refused, and an
-- UpdateAsync callback may not yield.
-- members: GlobalDataStore:SetAsync, GlobalDataStore:UpdateAsync
--- server
local Store = game:GetService("DataStoreService"):GetDataStore("docs_serialization")
local function Round(Value)
	Store:SetAsync("key", Value)
	return (Store:GetAsync("key"))
end
-- docs: https://create.roblox.com/docs/cloud-services/data-stores/versioning-listing-and-caching#serialization: "Serialization and deserialization support the following Luau data types"
print("boolean: " .. tostring(Round(false)))
print("number: " .. P.num(Round(0.5)))
print("string: " .. Round("h\u{E9}llo"))
local Table = Round({ Name = "x", List = { 1, 2, 3 } })
print("table: " .. Table.Name .. " " .. #Table.List .. " " .. P.num(Table.List[3]))
local Buffer = Round(buffer.fromstring("bytes"))
print("buffer: " .. type(Buffer) .. " " .. buffer.tostring(Buffer))
-- docs: https://create.roblox.com/docs/cloud-services/data-stores/versioning-listing-and-caching#serialization: "Numeric keys are translated into strings if the length of the table is 0"
local Sparse = Round({ [5] = "five" })
print("{ [5] = \"five\" }: [5] " .. tostring(Sparse[5]) .. ", [\"5\"] " .. tostring(Sparse["5"]))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#SetAsync: "a single byte greater than 127 will not be valid UTF-8 and the `Class.GlobalDataStore:SetAsync()` attempt will fail"
print("SetAsync of one byte 200: " .. (if pcall(Store.SetAsync, Store, "key", "\200") then "ok" else "error"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#UpdateAsync: "a single byte greater than 127 will not be valid UTF-8 and the `Class.GlobalDataStore:UpdateAsync()` attempt will fail"
print("UpdateAsync to one byte 200: " .. (if pcall(Store.UpdateAsync, Store, "key", function()
	return "\200"
end) then "ok" else "error"))
-- docs: https://create.roblox.com/docs/cloud-services/data-stores#update-data: "The callback function you pass into `Class.GlobalDataStore:UpdateAsync()|UpdateAsync()` does **not** have permission to yield."
Store:SetAsync("count", 1)
pcall(Store.UpdateAsync, Store, "count", function(Old)
	task.wait()
	return Old + 1
end)
print("after an UpdateAsync whose callback yields: " .. P.num((Store:GetAsync("count"))))
