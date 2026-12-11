#include "fixture.hpp"
static std::vector<Result> host(const std::vector<Hand>& h, const std::vector<Hand>& v, int sign) {
    std::vector<Result> out;
    for (auto hand : h) {
        Result partial[lanes]{};
        for (size_t j=0;j<v.size();++j) add(partial[j%lanes],contribution(hand,v[j],sign));
        for (int step=lanes/2;step;step/=2)
            for (int j=0;j<step;++j) add(partial[j],partial[j+step]);
        out.push_back(partial[0]);
    }
    return out;
}
int main() {
    std::puts("CPU FP32 reduction / CPU FP64 pair oracle");
    suite(host);
}
