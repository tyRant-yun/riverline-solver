#include "fixture.hpp"
#include <cuda_runtime.h>

static void check(cudaError_t status) {
    if (status != cudaSuccess) throw std::runtime_error(cudaGetErrorString(status));
}
template<class T> struct Buffer {
    T* p=nullptr;
    explicit Buffer(size_t n) { if(n) check(cudaMalloc(&p,n*sizeof(T))); }
    ~Buffer() { if(p) cudaFree(p); }
    Buffer(const Buffer&) = delete;
};
struct Event {
    cudaEvent_t id;
    Event() { check(cudaEventCreate(&id)); }
    ~Event() { cudaEventDestroy(id); }
};
__global__ void terminal(const Hand* hero,const Hand* opp,int n,int sign,Result* out) {
    __shared__ Result sums[lanes];
    int lane=threadIdx.x;
    Result value{};
    for(int j=lane;j<n;j+=lanes) add(value,contribution(hero[blockIdx.x],opp[j],sign));
    sums[lane]=value;
    __syncthreads();
    for(int step=lanes/2;step;step/=2) {
        if(lane<step) add(sums[lane],sums[lane+step]);
        __syncthreads();
    }
    if(lane==0) out[blockIdx.x]=sums[0];
}
static std::vector<Result> device(const std::vector<Hand>& h,const std::vector<Hand>& v,int sign) {
    if(h.empty()) return {};
    size_t free_bytes,total;
    check(cudaMemGetInfo(&free_bytes,&total));
    size_t input=(h.size()+v.size())*sizeof(Hand), output=h.size()*sizeof(Result);
    if(input+output+64ULL*1024*1024>free_bytes) throw std::runtime_error("VRAM reserve; run terminal_cpu");
    Buffer<Hand> hero(h.size()),opp(v.size());
    Buffer<Result> result(h.size());
    check(cudaMemcpy(hero.p,h.data(),h.size()*sizeof(Hand),cudaMemcpyHostToDevice));
    if(!v.empty()) check(cudaMemcpy(opp.p,v.data(),v.size()*sizeof(Hand),cudaMemcpyHostToDevice));
    Event start,stop;
    check(cudaEventRecord(start.id));
    terminal<<<unsigned(h.size()),lanes>>>(hero.p,opp.p,int(v.size()),sign,result.p);
    check(cudaGetLastError());
    check(cudaEventRecord(stop.id));
    check(cudaEventSynchronize(stop.id));
    float ms;
    check(cudaEventElapsedTime(&ms,start.id,stop.id));
    std::vector<Result> out(h.size());
    check(cudaMemcpy(out.data(),result.p,output,cudaMemcpyDeviceToHost));
    std::printf("GPU launches=1 kernel_ms=%g h2d_bytes=%zu d2h_bytes=%zu free_bytes=%zu\n",ms,input,output,free_bytes);
    return out;
}
int main() {
    try { suite(device); }
    catch(const std::exception& e) { std::fprintf(stderr,"%s\n",e.what()); return 1; }
}
