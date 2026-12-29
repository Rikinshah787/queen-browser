// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Asks the language model that comes with macOS. It runs on this Mac. Apple also has a
// model on its servers, with another name, and nothing here uses that one.
//
// There are no macros in this file, because only the complete Xcode can build those.

import Foundation
import FoundationModels

/// One part of the answer.
private struct Field: Decodable {
  let name: String
  let about: String
  /// The only values that are possible. Nothing means any text.
  let choices: [String]?
}

/// 0 if the model can be used. The other numbers are explained in `lib.rs`.
@_cdecl("queen_mac_model_state")
public func state() -> Int32 {
  switch SystemLanguageModel.default.availability {
  case .available: 0
  case .unavailable(.deviceNotEligible): 1
  case .unavailable(.appleIntelligenceNotEnabled): 2
  case .unavailable(.modelNotReady): 3
  case .unavailable: 4
  }
}

/// Calls `reply` once, on the main thread, with 0 and the answer as JSON, or with the number
/// of a problem and its text.
@_cdecl("queen_mac_model_ask")
public func ask(
  instructions: UnsafePointer<CChar>, prompt: UnsafePointer<CChar>, fields: UnsafePointer<CChar>,
  maxTokens: Int32, context: UnsafeMutableRawPointer,
  reply: @escaping @convention(c) (UnsafeMutableRawPointer, Int32, UnsafePointer<CChar>) -> Void
) {
  let (instructions, prompt) = (String(cString: instructions), String(cString: prompt))
  let fields = Data(String(cString: fields).utf8)
  nonisolated(unsafe) let context = context
  Task { @MainActor in
    var result: (Int32, String)
    do {
      let session = LanguageModelSession(instructions: instructions)
      let options = GenerationOptions(samplingMode: .greedy, maximumResponseTokens: Int(maxTokens))
      let answer = try await session.respond(to: prompt, schema: schema(fields), options: options)
      result = (0, answer.content.jsonString)
    } catch LanguageModelError.contextSizeExceeded {
      result = (1, "the text is too long")
    } catch LanguageModelError.guardrailViolation, LanguageModelError.refusal {
      result = (2, "the model does not want to answer this")
    } catch {
      result = (3, error.localizedDescription)
    }
    reply(context, result.0, result.1)
  }
}

private func schema(_ json: Data) throws -> GenerationSchema {
  let fields = try JSONDecoder().decode([Field].self, from: json)
  let properties = fields.map { field in
    let kind =
      if let choices = field.choices {
        DynamicGenerationSchema(name: field.name, anyOf: choices)
      } else {
        DynamicGenerationSchema(type: String.self)
      }
    return DynamicGenerationSchema.Property(name: field.name, description: field.about, schema: kind)
  }
  return try GenerationSchema(
    root: DynamicGenerationSchema(name: "Answer", properties: properties), dependencies: [])
}
