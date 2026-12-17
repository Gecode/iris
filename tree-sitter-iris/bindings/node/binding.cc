#include <napi.h>

typedef struct TSLanguage TSLanguage;
extern "C" const TSLanguage *tree_sitter_iris();
extern "C" const TSLanguage *tree_sitter_iris_pattern();

static const napi_type_tag LANGUAGE_TYPE_TAG = {0x8AF2E5212AD58ABF,
                                                0xD5006CAD83ABBA16};

static Napi::Object Init(Napi::Env env, Napi::Object exports) {
  auto outer = Napi::Object::New(env);
  outer["name"] = Napi::String::New(env, "iris");
  // Node externals require mutable pointers; these static tables stay
  // read-only.
  auto outer_language = Napi::External<TSLanguage>::New(
      env, const_cast<TSLanguage *>(tree_sitter_iris()));
  outer_language.TypeTag(&LANGUAGE_TYPE_TAG);
  outer["language"] = outer_language;
  exports["iris"] = outer;
  auto pattern = Napi::Object::New(env);
  pattern["name"] = Napi::String::New(env, "iris_pattern");
  auto pattern_language = Napi::External<TSLanguage>::New(
      env, const_cast<TSLanguage *>(tree_sitter_iris_pattern()));
  pattern_language.TypeTag(&LANGUAGE_TYPE_TAG);
  pattern["language"] = pattern_language;
  exports["pattern"] = pattern;
  return exports;
}
NODE_API_MODULE(tree_sitter_iris_binding, Init)
