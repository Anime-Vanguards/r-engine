-- parity: loopback
-- EncodingService's Base64 as the reference states it, on the format's own test vectors (RFC 4648, section 10), and a byte string
-- with every value there and back; what is not Base64 raises.
-- members: EncodingService:Base64Encode, EncodingService:Base64Decode
--- server
local Encoding = game:GetService("EncodingService")
local function Encode(Text)
	return buffer.tostring(Encoding:Base64Encode(buffer.fromstring(Text)))
end
local function Decode(Text)
	return buffer.tostring(Encoding:Base64Decode(buffer.fromstring(Text)))
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/EncodingService#Base64Encode: "Encodes binary data from a buffer into Base64 format, returning the result as a new buffer."
print("encoded: " .. Encode("f") .. " " .. Encode("fo") .. " " .. Encode("foo") .. " " .. Encode("foob") .. " " .. Encode("fooba") .. " " .. Encode("foobar"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/EncodingService#Base64Decode: "decodes it into a new `Library.buffer`"
print("decoded: " .. Decode("Zg==") .. " " .. Decode("Zm8=") .. " " .. Decode("Zm9v") .. " " .. Decode("Zm9vYg==") .. " " .. Decode("Zm9vYmE=") .. " " .. Decode("Zm9vYmFy"))
local Bytes = {}
for Byte = 0, 255 do
	Bytes[Byte + 1] = string.char(Byte)
end
local All = table.concat(Bytes)
print("every byte there and back: " .. tostring(Decode(Encode(All)) == All))
-- docs: https://create.roblox.com/docs/reference/engine/classes/EncodingService#Base64Decode: "If the input is not valid Base64 data, this method throws an error."
print("decoding \"****\": " .. (if pcall(Decode, "****") then "ok" else "error"))
P.meet("done")
--- client
P.meet("done")
