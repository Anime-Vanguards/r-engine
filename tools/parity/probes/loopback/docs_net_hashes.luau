-- parity: loopback
-- EncodingService's hashes as the reference states them: each algorithm's digest of "abc" (the algorithms' published test
-- vectors) at the stated size, of a string as a string and of a buffer as a buffer.
-- members: EncodingService:ComputeStringHash, EncodingService:ComputeBufferHash
--- server
local Encoding = game:GetService("EncodingService")
local function Hex(Text)
	return (string.gsub(Text, ".", function(Char)
		return string.format("%02x", string.byte(Char))
	end))
end
-- docs: https://create.roblox.com/docs/reference/engine/enums/HashAlgorithm: "Used to compute a 128-bit (16-byte) hash digest using the [MD5](https://en.wikipedia.org/wiki/MD5) algorithm.", "Used to compute a 160-bit (20-byte) hash digest using the", "Used to compute a 256-bit (32-byte) hash digest using the"
for _, Name in { "Md5", "Sha1", "Sha256", "Blake2b", "Blake3" } do
	local Algorithm = (Enum.HashAlgorithm :: any)[Name]
	-- docs: https://create.roblox.com/docs/reference/engine/classes/EncodingService#ComputeStringHash: "Computes a cryptographic hash of a string using the specified algorithm."
	local OfString = Encoding:ComputeStringHash("abc", Algorithm)
	print(Name .. ": " .. Hex(OfString))
	-- docs: https://create.roblox.com/docs/reference/engine/classes/EncodingService#ComputeBufferHash: "Returns a new `Library.buffer` with the binary data."
	print(Name .. " of a buffer, the same: " .. tostring(buffer.tostring(Encoding:ComputeBufferHash(buffer.fromstring("abc"), Algorithm)) == OfString))
end
P.meet("done")
--- client
P.meet("done")
