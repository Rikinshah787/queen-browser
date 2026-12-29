// Sends the model of macOS long texts of random letters. If they went to a server, somebody would have to upload them.
import Foundation
import FoundationModels
let model = SystemLanguageModel.default
var sent = 0
for i in 1...Int(CommandLine.arguments[1])! {
  let words = (0..<1500).map { _ in String((0..<5).map { _ in "abcdefghijklmnopqrstuvwxyz0123456789".randomElement()! }) }
  let text = words.joined(separator: " ")
  let start = Date()
  do {
    let session = LanguageModelSession(instructions: "Answer in one word.")
    let answer = try await session.respond(to: "How many words are in this text?\n" + text, options: GenerationOptions(samplingMode: .greedy, maximumResponseTokens: 20))
    sent += text.utf8.count
    print(i, text.utf8.count, "bytes,", String(format: "%.1f s:", Date().timeIntervalSince(start)), answer.content.prefix(60))
  } catch { print(i, "error", error) }
}
print("sent to the model:", sent, "bytes")
