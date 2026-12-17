-- parity: loopback
-- EncodingService's compression as the reference states it: what DecompressBuffer gives back, the size GetDecompressedBufferSize
-- reports, the levels Zstd takes, and a buffer that is not compressed data.
-- members: EncodingService:CompressBuffer, EncodingService:DecompressBuffer, EncodingService:GetDecompressedBufferSize
--- server
local Encoding = game:GetService("EncodingService")
local Zstd = Enum.CompressionAlgorithm.Zstd
local Text = string.rep("What you compress comes back. ", 100)
local Data = buffer.fromstring(Text)
-- docs: https://create.roblox.com/docs/reference/engine/classes/EncodingService#CompressBuffer: "Compresses the binary data stored in a `Library.buffer` using the specified compression algorithm and compression level."
local Packed = Encoding:CompressBuffer(Data, Zstd)
print("3000 repetitive bytes compressed take fewer: " .. tostring(buffer.len(Packed) < 3000))
-- docs: https://create.roblox.com/docs/reference/engine/classes/EncodingService#GetDecompressedBufferSize: "Returns the expected decompressed size of a compressed buffer, or nil if the size is unknown or invalid."
print("GetDecompressedBufferSize: " .. tostring(Encoding:GetDecompressedBufferSize(Packed, Zstd)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/EncodingService#DecompressBuffer: "`Library.buffer` with the decompressed binary data"
print("DecompressBuffer gives it back: " .. tostring(buffer.tostring(Encoding:DecompressBuffer(Packed, Zstd)) == Text))
-- docs: https://create.roblox.com/docs/reference/engine/classes/EncodingService#CompressBuffer: "For `Enum.CompressionAlgorithm.Zstd`, the allowed compression values are from -7 to 22 inclusive."
for _, Level in { -8, -7, 22, 23 } do
	local Ok, Made = pcall(Encoding.CompressBuffer, Encoding, Data, Zstd, Level)
	print("level " .. Level .. ": " .. (if not Ok then "error" elseif buffer.tostring(Encoding:DecompressBuffer(Made, Zstd)) == Text then "comes back" else "differs"))
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/EncodingService#GetDecompressedBufferSize: "When a `nil` is returned, attempting to use `Class.EncodingService.DecompressBuffer` on this `Library.buffer` will throw an error."
print("a buffer that is not compressed: size " .. tostring(Encoding:GetDecompressedBufferSize(Data, Zstd)) .. ", DecompressBuffer " .. (if pcall(Encoding.DecompressBuffer, Encoding, Data, Zstd) then "ok" else "error"))
P.meet("done")
--- client
P.meet("done")
