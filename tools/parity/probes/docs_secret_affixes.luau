-- Secret:AddPrefix and AddSuffix as the secrets store guide shows them (expected/docs_secret_affixes.txt and its server file name the
-- page), on a secret named test_secret set for local testing (Studio's Local Secrets; in r-engine the harness makes it with
-- Context.Secret), and HttpService:GetSecret on a client, which raises the error the page quotes.
-- members: Secret:AddPrefix, Secret:AddSuffix, HttpService:GetSecret
local HttpService = game:GetService("HttpService")
if not game:GetService("RunService"):IsServer() then
	-- docs: "If you try to access a secret during local playtesting, you receive a `Can't find secret with given key` error. You
	-- receive an identical error if you try to access secrets from a client script."
	print("client get-secret " .. P.try(function()
		return HttpService:GetSecret("test_secret")
	end))
	return
end
if Context then
	Context.Secret("test_secret", "docs-probe-value", "my.example.com")
end
local testSecret = HttpService:GetSecret("test_secret")
-- docs: "print(testSecret) --> Secret(test_secret)"
print(testSecret)
local prefix = "https://my.example.com/endpoint?apiKey="
local suffix = "&user=username"
local url = testSecret:AddPrefix(prefix)
url = url:AddSuffix(suffix)
-- docs: "print(url) --> https://my.example.com/endpoint?apiKey=Secret(test_secret)&user=username"
print(url)
