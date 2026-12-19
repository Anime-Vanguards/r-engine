-- HttpService:CreateWebStreamClient ("available in Studio only") where a call cannot connect: no
-- arguments, a client type that is no WebStreamClientType, options that are no table, and options with no URL, in a play test's server
-- and client. No call names a URL, so none can make a request.
-- members: HttpService:CreateWebStreamClient
local HttpService = game:GetService("HttpService")
local Raw = Enum.WebStreamClientType.RawStream
print("no arguments " .. P.try(function()
	return typeof((HttpService :: any):CreateWebStreamClient())
end))
print("type only " .. P.try(function()
	return typeof((HttpService :: any):CreateWebStreamClient(Raw))
end))
print("wrong enum " .. P.try(function()
	return typeof((HttpService :: any):CreateWebStreamClient(Enum.Material.Plastic, {}))
end))
print("number type " .. P.try(function()
	return typeof((HttpService :: any):CreateWebStreamClient(99, {}))
end))
print("options number " .. P.try(function()
	return typeof((HttpService :: any):CreateWebStreamClient(Raw, 5))
end))
print("options empty " .. P.try(function()
	return typeof((HttpService :: any):CreateWebStreamClient(Raw, {}))
end))
print("options no url " .. P.try(function()
	return typeof((HttpService :: any):CreateWebStreamClient(Raw, { Method = "GET" }))
end))
