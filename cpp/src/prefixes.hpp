#pragma once

#include "memory.hpp"

#include <algorithm>
#include <bit>
#include <cstddef>
#include <span>
#include <string_view>
#include <utility>

namespace iris::detail {

/**
 * The leading literal text of the labels of `sections` or of the patterns
 * of a choice, sorted, each with its place in declaration order
 *
 * Reading finds the texts that a line or token starts with by walking the
 * input once, however many a reader spec lists. The texts are normalized: a
 * space stands for one or more spaces and tabs, none are beside a colon, and
 * a colon stands for itself with any padding. A pattern takes that padding
 * only where it has blanks itself, so its text only selects it for a test.
 */
template <class Place> class Prefixes {
public:
  using Entry = std::pair<String, Place>;

  void add(String text, Place place) {
    sorted_.emplace_back(std::move(text), place);
  }
  /// Sort the texts, after the last is added
  void sort() { std::ranges::sort(sorted_); }

  [[nodiscard]] bool empty() const { return sorted_.empty(); }
  /// The texts in byte order, and equal ones in declaration order
  [[nodiscard]] std::span<const Entry> sorted() const { return sorted_; }

  /**
   * Call `found` with the place of each text that `input` starts with and
   * the offset where the text ends in it, shorter texts first, and return
   * the number of bytes compared
   */
  std::size_t walk(std::string_view input, auto &&found) const {
    // Every one of `texts` has the same first `depth` bytes, which end at
    // `at` in the input
    std::span<const Entry> texts = sorted_;
    std::size_t depth = 0;
    std::size_t at = 0;
    std::size_t compared = 0;
    bool after_colon = false;
    while (true) {
      // The texts that end here sort before those that go on
      while (!texts.empty() && (texts.front().first.size() == depth)) {
        found(texts.front().second, at);
        compared++;
        texts = texts.subspan(1);
      }
      if (texts.empty())
        return compared;
      std::size_t next = at;
      while ((next < input.size()) &&
             ((input[next] == ' ') || (input[next] == '\t')))
        next++;
      const bool colon = (next < input.size()) && (input[next] == ':');
      char byte = ' ';
      compared += next - at + 1;
      if ((next == at) || after_colon || colon) {
        if (next == input.size())
          return compared;
        byte = input[next++];
      }
      at = next;
      after_colon = byte == ':';
      const auto key = [depth](const Entry &text) {
        return static_cast<unsigned char>(text.first[depth]);
      };
      const auto wanted = static_cast<unsigned char>(byte);
      if ((key(texts.front()) != wanted) || (key(texts.back()) != wanted)) {
        compared += 2 * static_cast<std::size_t>(std::bit_width(texts.size()));
        const auto range = std::ranges::equal_range(texts, wanted, {}, key);
        texts = {range.begin(), range.end()};
      }
      depth++;
    }
  }

private:
  Seq<Entry> sorted_;
};

} // namespace iris::detail
