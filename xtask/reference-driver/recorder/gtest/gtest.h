// The parts of GoogleTest that the recorded tests use. The checks do nothing:
// the recorder only needs the calls that the tests make. A failed `ASSERT`
// still ends a test, because the code after it may rely on the condition.
#pragma once

#include <memory>
#include <vector>

namespace testing {

struct Sink {
    template <class T> Sink &operator<<(const T &) { return *this; }
};

// Lets `return Discard() & Sink() << "text";` have the type `void`.
struct Discard {
    void operator&(Sink &) {}
    void operator&(Sink &&) {}
};

class Test {
  public:
    virtual ~Test() = default;
    void run() {
        SetUp();
        TestBody();
        TearDown();
    }

  protected:
    virtual void SetUp() {}
    virtual void TearDown() {}
    virtual void TestBody() = 0;
};

struct Entry {
    const char *suite;
    const char *name;
    std::unique_ptr<Test> (*create)();
};

inline std::vector<Entry> &entries() {
    static std::vector<Entry> all;
    return all;
}

struct Registration {
    explicit Registration(Entry entry) { entries().push_back(entry); }
};

class AssertionResult {
  public:
    explicit AssertionResult(bool) {}
    template <class T> AssertionResult &operator<<(const T &) { return *this; }
};
inline AssertionResult AssertionSuccess() { return AssertionResult(true); }
inline AssertionResult AssertionFailure() { return AssertionResult(false); }

} // namespace testing

#define RECORDER_TEST(suite, name, base)                                       \
    class suite##_##name##_Test : public base {                                \
        void TestBody() override;                                              \
        static ::testing::Registration registration;                           \
    };                                                                         \
    ::testing::Registration suite##_##name##_Test::registration(               \
        {#suite, #name, []() -> std::unique_ptr<::testing::Test> {             \
             return std::make_unique<suite##_##name##_Test>();                 \
         }});                                                                  \
    void suite##_##name##_Test::TestBody()

#define TEST(suite, name) RECORDER_TEST(suite, name, ::testing::Test)
#define TEST_F(suite, name) RECORDER_TEST(suite, name, suite)

#define RECORDER_ASSERT(condition)                                             \
    if (condition) {                                                           \
    } else                                                                     \
        return ::testing::Discard() & ::testing::Sink()
#define ASSERT_TRUE(...) RECORDER_ASSERT(static_cast<bool>(__VA_ARGS__))
#define ASSERT_FALSE(...) RECORDER_ASSERT(!static_cast<bool>(__VA_ARGS__))
#define ASSERT_EQ(a, b) RECORDER_ASSERT((a) == (b))
#define ASSERT_GE(a, b) RECORDER_ASSERT((a) >= (b))
#define ASSERT_GT(a, b) RECORDER_ASSERT((a) > (b))

// Evaluates the arguments, since they may contain calls to record.
#define RECORDER_EXPECT(...)                                                   \
    if (((void)(__VA_ARGS__)), true) {                                         \
    } else                                                                     \
        ::testing::Sink()
#define EXPECT_TRUE(...) RECORDER_EXPECT(__VA_ARGS__)
#define EXPECT_FALSE(...) RECORDER_EXPECT(__VA_ARGS__)
#define EXPECT_EQ(a, b) RECORDER_EXPECT((a), (b))
#define EXPECT_GE(a, b) RECORDER_EXPECT((a), (b))
#define EXPECT_GT(a, b) RECORDER_EXPECT((a), (b))
#define EXPECT_NEAR(a, b, limit) RECORDER_EXPECT((a), (b))
#define EXPECT_STREQ(a, b) RECORDER_EXPECT((a), (b))
#define EXPECT_PRED_FORMAT2(format, a, b) RECORDER_EXPECT((a), (b))
#define EXPECT_THROW(statement, exception)                                     \
    if (([&]() {                                                               \
            try {                                                              \
                statement;                                                     \
            } catch (const exception &) {                                      \
            }                                                                  \
        }()),                                                                  \
        true) {                                                                \
    } else                                                                     \
        ::testing::Sink()
