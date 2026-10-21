__device__ unsigned int g;

__global__ void var() {
    unsigned int r1;
    r1 = threadIdx.x;
    g = r1;
    return;
}