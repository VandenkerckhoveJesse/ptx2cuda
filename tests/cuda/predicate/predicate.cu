__device__ float g;

__global__ void predicate() {
    bool p1;
    p1 = (threadIdx.x == blockIdx.x);

    if (p1) {
        g = -1.5f;
    }
}